use std::time::{Duration, Instant};

use super::*;

const KEY: u64 = 0x1234;
const PAYLOAD: &[u8] = b"the driver's own bytes";

#[test]
fn a_file_of_this_key_gives_its_payload_back() {
    assert_eq!(unwrap(&wrap(PAYLOAD, KEY), KEY), Ok(PAYLOAD));
}

#[test]
fn a_file_of_another_key_is_stale() {
    assert_eq!(unwrap(&wrap(PAYLOAD, KEY), KEY + 1), Err(Reject::Stale));
}

#[test]
fn the_key_follows_the_adapter_the_driver_and_the_shaders() {
    let base = adapter();
    let key = key_of(&base, 1);
    assert_eq!(key, key_of(&base.clone(), 1));
    assert_ne!(key, key_of(&base, 2), "another set of shaders");
    let mut other = base.clone();
    other.device += 1;
    assert_ne!(key, key_of(&other, 1), "another adapter");
    let mut updated = base.clone();
    updated.driver_info = "26.1".into();
    assert_ne!(key, key_of(&updated, 1), "another driver");
}

#[test]
fn a_damaged_file_is_not_handed_to_the_driver() {
    let file = wrap(PAYLOAD, KEY);
    for at in 0..file.len() {
        let mut damaged = file.clone();
        damaged[at] ^= 0x40;
        assert!(unwrap(&damaged, KEY).is_err(), "byte {at} flipped");
    }
    for length in 0..file.len() {
        assert!(unwrap(&file[..length], KEY).is_err(), "cut to {length}");
    }
    let mut longer = file.clone();
    longer.push(0);
    assert_eq!(unwrap(&longer, KEY), Err(Reject::Corrupt));
}

fn adapter() -> wgpu::AdapterInfo {
    wgpu::AdapterInfo {
        name: "a".into(),
        vendor: 0x1002,
        device: 7,
        driver: "d".into(),
        driver_info: "26.0".into(),
        ..wgpu::AdapterInfo::new(wgpu::DeviceType::DiscreteGpu, wgpu::Backend::Vulkan)
    }
}

/// A device on the test adapter, with the cache feature when `cache` asks for it, or `None`
/// where the machine cannot give one.
fn device(cache: bool) -> Option<(wgpu::Device, wgpu::AdapterInfo)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = crate::test_adapter::request(&instance)?;
    if cache && !adapter.features().contains(wgpu::Features::PIPELINE_CACHE) {
        return None;
    }
    let required_features = if cache {
        wgpu::Features::PIPELINE_CACHE
    } else {
        wgpu::Features::empty()
    };
    let (device, _) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features,
        ..Default::default()
    }))
    .ok()?;
    Some((device, adapter.get_info()))
}

/// Compiles one pipeline through the device's cache, so there is something to save.
fn compile(device: &wgpu::Device) {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl("@compute @workgroup_size(1) fn main() {}".into()),
    });
    let cache = handle(device);
    let _ = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: None,
        compilation_options: Default::default(),
        cache: cache.as_ref(),
    });
}

fn only_file(directory: &Path) -> PathBuf {
    let mut files: Vec<PathBuf> = std::fs::read_dir(directory)
        .expect("the cache directory")
        .map(|entry| entry.expect("an entry").path())
        .collect();
    assert_eq!(files.len(), 1, "{files:?}");
    files.remove(0)
}

/// Waits for the load and save threads, as the process does before it exits.
fn settle() {
    assert!(gpu_workers::finish_within(Duration::from_secs(60)));
}

/// Installs, compiles and drops, which saves.
fn launch(
    device: &wgpu::Device,
    info: &wgpu::AdapterInfo,
    shaders: u64,
    directory: &Path,
) -> Loaded {
    let installed = install(device, info, shaders, directory).expect("a cache");
    assert!(handle(device).is_some());
    compile(device);
    let loaded = installed.loaded().expect("a cache");
    drop(installed);
    assert!(handle(device).is_none(), "a dropped cache is forgotten");
    settle();
    loaded
}

/// The load is on another thread, so the first pipeline can be asked for before it ends. With no
/// file it still gets a cache, and with one it gets the file's.
#[test]
fn a_pipeline_asked_for_before_the_load_ends_waits_for_it() {
    let Some((device, info)) = device(true) else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("pipeline-cache-early");
    let directory = scratch.path().join("pipelines");
    LOAD_DELAY.set(Duration::from_millis(300));
    for expected in [false, true] {
        let start = Instant::now();
        let installed = install(&device, &info, 1, &directory).expect("a cache");
        assert!(
            start.elapsed() < Duration::from_millis(300),
            "install returns before the load"
        );
        assert!(handle(&device).is_some(), "the first pipeline has a cache");
        compile(&device);
        assert_eq!(
            matches!(installed.loaded(), Some(Loaded::Bytes(_))),
            expected
        );
        drop(installed);
        settle();
    }
}

#[test]
fn dropping_the_cache_does_not_wait_for_the_write() {
    let Some((device, info)) = device(true) else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("pipeline-cache-drop");
    let directory = scratch.path().join("pipelines");
    let installed = install(&device, &info, 1, &directory).expect("a cache");
    compile(&device);
    SAVE_DELAY.set(Duration::ZERO);
    assert!(installed.loaded().is_some());
    drop(installed);
    settle();
    std::fs::remove_file(only_file(&directory)).expect("removing it");

    let installed = install(&device, &info, 1, &directory).expect("a cache");
    compile(&device);
    assert!(installed.loaded().is_some());
    SAVE_DELAY.set(Duration::from_millis(300));
    drop(installed);
    assert_eq!(
        std::fs::read_dir(&directory)
            .expect("the directory")
            .count(),
        0,
        "the drop returned before the write"
    );
    settle();
    only_file(&directory);
}

#[test]
fn a_second_launch_loads_what_the_first_saved() {
    let Some((device, info)) = device(true) else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("pipeline-cache-reuse");
    let directory = scratch.path().join("pipelines");
    assert_eq!(launch(&device, &info, 1, &directory), Loaded::Nothing);
    let first = only_file(&directory);
    assert!(matches!(
        launch(&device, &info, 1, &directory),
        Loaded::Bytes(bytes) if bytes > 0
    ));
    assert_eq!(
        launch(&device, &info, 2, &directory),
        Loaded::Rejected(Reject::Stale),
        "other shaders"
    );
    assert_eq!(only_file(&directory), first);
    assert!(
        matches!(launch(&device, &info, 2, &directory), Loaded::Bytes(_)),
        "rebuilt for the new shaders"
    );
}

#[test]
fn a_corrupt_file_is_discarded_and_rewritten() {
    let Some((device, info)) = device(true) else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("pipeline-cache-corrupt");
    let directory = scratch.path();
    launch(&device, &info, 1, directory);
    let path = only_file(directory);
    let mut file = std::fs::read(&path).expect("the saved cache");
    *file.last_mut().expect("a payload") ^= 0xff;
    std::fs::write(&path, &file).expect("damaging it");
    assert_eq!(
        launch(&device, &info, 1, directory),
        Loaded::Rejected(Reject::Corrupt)
    );
    assert!(matches!(
        launch(&device, &info, 1, directory),
        Loaded::Bytes(_)
    ));

    std::fs::write(&path, b"not a cache at all, but long enough for a header").expect("writing");
    assert_eq!(
        launch(&device, &info, 1, directory),
        Loaded::Rejected(Reject::NotOurs)
    );
}

/// A file whose own header is sound and whose wgpu header names another adapter: wgpu reports
/// that as an error, which uncaught would end the process.
#[test]
fn data_wgpu_refuses_is_an_empty_cache_and_not_a_crash() {
    let Some((device, info)) = device(true) else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("pipeline-cache-refused");
    let directory = scratch.path();
    launch(&device, &info, 1, directory);
    let path = only_file(directory);
    let file = std::fs::read(&path).expect("the saved cache");
    let key = key_of(&info, 1);
    let mut data = unwrap(&file, key).expect("a sound file").to_vec();
    // wgpu's header: 8 magic, 4 version, 4 pointer size, 1 backend, then the adapter's key.
    data[20] ^= 0xff;
    std::fs::write(&path, wrap(&data, key)).expect("writing");
    assert_eq!(
        launch(&device, &info, 1, directory),
        Loaded::Rejected(Reject::Refused)
    );
}

#[test]
fn a_device_without_the_feature_has_no_cache_and_writes_nothing() {
    let Some((device, info)) = device(false) else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("pipeline-cache-none");
    let directory = scratch.path().join("pipelines");
    assert!(install(&device, &info, 1, &directory).is_none());
    assert!(handle(&device).is_none());
    compile(&device);
    save(&device);
    assert!(!directory.exists());
}

/// A cache that began with this build's file is warm, one that began empty is cold, and asking
/// never waits for the load: a load still running says so.
#[test]
fn warmth_is_the_file_this_build_wrote_and_never_waits_for_the_load() {
    let Some((device, info)) = device(true) else {
        return;
    };
    assert_eq!(warmth(&device), Warmth::Cold, "nothing installed");
    let scratch = oag_testdata::scratch::dir("pipeline-cache-warmth");
    let directory = scratch.path().join("pipelines");
    LOAD_DELAY.set(Duration::from_millis(300));
    for (shaders, expected) in [(1, Warmth::Cold), (1, Warmth::Warm), (2, Warmth::Cold)] {
        let installed = install(&device, &info, shaders, &directory).expect("a cache");
        let start = Instant::now();
        assert_eq!(warmth(&device), Warmth::Loading, "shaders {shaders}");
        assert!(
            start.elapsed() < Duration::from_millis(300),
            "it waited for the load"
        );
        compile(&device);
        assert!(installed.loaded().is_some());
        assert_eq!(warmth(&device), expected, "shaders {shaders}");
        drop(installed);
        settle();
    }
    LOAD_DELAY.set(Duration::ZERO);
}
