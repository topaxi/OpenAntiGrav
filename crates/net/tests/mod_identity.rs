//! Two copies of one mod are the same only file for file: a string or an icon apart, a LAN
//! list, a server room and a player-hosted room all say another version, and a folder and its
//! packages are one mod. No disc
//! (`docs/architecture/adr/0119-a-network-race-takes-only-the-same-mod-and-keeps-none-it-was-sent.md`).

use std::io::{Cursor, Write};
use std::path::Path;

use oag_mod::share::{Limits, package};
use oag_net::discovery::{Advert, Compat, Local, NO_MODS, compat};
use oag_net::online::rooms::{Config, Rooms};
use oag_net::race_mods::{Installed, lacking, overall_hash};
use oag_net::wire::PROTOCOL;
use oag_net::wire::online::{Edition, Message, Refusal, RoomSettings};
use oag_raceplay::race_mods::mounting::{
    Identity, content_hash, entry, found, race_layering, whole_hash,
};
use oag_replay::RaceMod;
use oag_testdata::scratch::TempDir;
use zip::write::SimpleFileOptions;

const TITLE: &str = "Wipeout Pulse";

const MANIFEST: &str = "toml-schema = { location = \"https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd\", version = \"1.0.0\" }\n\
     [mod]\nid = \"test.mod\"\nname = \"Test\"\nversion = \"1.0.0\"\nauthors = [\"Ada\"]\n\
     description = \"t\"\nlicense = \"MIT\"\n\
     [icons]\nbadge = \"icons/badge.png\"\n\
     [weapon-stats.elimination.leachbeam]\ndamage = 0.2\n";

const FILES: [(&str, &str); 4] = [
    ("oag-mod.toml", MANIFEST),
    ("strings/english.toml", "HELLO = \"hello\"\n"),
    ("icons/badge.png", "not really a picture"),
    ("fallback/wipeout-pulse/table.xml", "<t/>"),
];

fn write(dir: &Path, name: &str, text: &str) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// The mod as a folder, with `changed` written over one of its files.
fn folder(label: &str, changed: Option<(&str, &str)>) -> (TempDir, oag_mod::Mod) {
    let dir = oag_testdata::scratch::dir(&format!("mod-identity-{label}"));
    for (name, text) in FILES {
        write(&dir, name, text);
    }
    if let Some((name, text)) = changed {
        write(&dir, name, text);
    }
    let module = oag_mod::Mod::open(&dir).unwrap();
    (dir, module)
}

/// `module`'s files in a zip on disk under the wrapping directory `under`.
fn zipped(module: &oag_mod::Mod, under: &str, at: &Path) -> oag_mod::Mod {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for name in module.names() {
        writer
            .start_file(format!("{under}{name}"), SimpleFileOptions::default())
            .unwrap();
        writer
            .write_all(&module.read(&name).unwrap().unwrap())
            .unwrap();
    }
    std::fs::write(at, writer.finish().unwrap().into_inner()).unwrap();
    oag_mod::Mod::open(at).unwrap()
}

#[test]
fn a_folder_a_zip_and_a_package_of_one_mod_are_the_same_mod() {
    let (dir, module) = folder("forms", None);
    let whole = whole_hash(&module);
    // What an author's working tree holds beside the mod.
    write(&dir, "guest/src/lib.rs", "fn main() {}");
    write(&dir, "target/debug/out", "built");
    write(&dir, ".git/HEAD", "ref");
    write(&dir, "strings/.DS_Store", "junk");
    assert_eq!(whole_hash(&module), whole, "working files are not the mod");

    let out = oag_testdata::scratch::dir("mod-identity-forms-out");
    let oagmod = out.join("test.oagmod");
    std::fs::write(&oagmod, package(&module, Limits::LAN).unwrap()).unwrap();
    assert_eq!(whole_hash(&oag_mod::Mod::open(&oagmod).unwrap()), whole);
    let (_clean, clean) = folder("forms-clean", None);
    assert_eq!(
        whole_hash(&zipped(&clean, "test/", &out.join("test.zip"))),
        whole
    );

    // A file the manifest names is part of the mod wherever it lies.
    write(&dir, "guest/extra.png", "x");
    assert_eq!(whole_hash(&module), whole);
}

#[test]
fn a_change_to_any_file_of_a_mod_is_another_version() {
    let (_h, host) = folder("any-host", None);
    for (what, change) in [
        ("a string", ("strings/english.toml", "HELLO = \"howdy\"\n")),
        ("an icon", ("icons/badge.png", "another picture")),
        ("a new file", ("README.md", "notes")),
        ("a table", ("fallback/wipeout-pulse/table.xml", "<u/>")),
    ] {
        let (_j, joiner) = folder("any-joiner", Some(change));
        assert_ne!(whole_hash(&joiner), whole_hash(&host), "{what}");
    }
}

fn installed(m: &oag_mod::Mod) -> Installed {
    Installed {
        id: m.manifest.id.clone(),
        whole: whole_hash(m),
    }
}

fn edition(listed: &[RaceMod], installed: Vec<Installed>) -> Edition {
    Edition {
        flies: Vec::new(),
        family: String::new(),
        title: TITLE.into(),
        platform: "PSP".into(),
        content: overall_hash(listed),
        mods: listed.to_vec(),
        installed,
        runs_code: Vec::new(),
        build: "b".into(),
    }
}

fn refusal(rooms: &mut Rooms, id: u32) -> (Refusal, String) {
    match rooms
        .take_outbox()
        .into_iter()
        .rev()
        .find(|(to, _)| *to == id)
    {
        Some((_, Message::Rejected { code, text })) => (code, text),
        other => panic!("not refused: {other:?}"),
    }
}

fn settings() -> RoomSettings {
    RoomSettings {
        title: TITLE.into(),
        class: "venom".into(),
        mode: "single_race".into(),
        max_players: 4,
        ..RoomSettings::default()
    }
}

#[test]
fn a_copy_differing_in_a_string_or_an_icon_is_refused_by_a_lan_list_and_both_rooms() {
    let (_h, host) = folder("rooms-host", None);
    let listed = [entry(&host, Vec::new())];
    for change in [
        ("strings/english.toml", "HELLO = \"howdy\"\n"),
        ("icons/badge.png", "another picture"),
    ] {
        let (_j, joiner) = folder("rooms-joiner", Some(change));
        assert_eq!(
            content_hash(&joiner),
            content_hash(&host),
            "the race files do not differ, so only the whole hash can tell"
        );
        let theirs = [installed(&joiner)];
        let lacked = lacking(&listed, &theirs);
        assert_eq!(lacked.differing, vec![&listed[0]], "{change:?}");
        assert!(lacked.absent.is_empty());

        // The LAN list.
        let advert = Advert {
            family: String::new(),
            shared_circuit: String::new(),
            protocol: PROTOCOL,
            port: 1,
            hash: [0; 32],
            name: "ada".into(),
            title: TITLE.into(),
            platform: "PSP".into(),
            build: "b".into(),
            content: overall_hash(&listed),
            mods: listed.to_vec(),
            mode: "single_race".into(),
            max: 8,
            track: String::new(),
            circuit: String::new(),
            ship: String::new(),
            people: 1,
        };
        let local = Local {
            family: "",
            protocol: PROTOCOL,
            build: "b",
            title: TITLE,
            platform: "PSP",
            content: NO_MODS,
            installed: &theirs,
        };
        assert_eq!(compat(&local, &advert), Compat::OtherContent);

        // A server room, and a player-hosted one.
        let off = Edition {
            content: NO_MODS,
            ..edition(&[], theirs.to_vec())
        };
        let mine = edition(&listed, vec![installed(&host)]);
        let mut server = Rooms::new(Config {
            titles: vec![mine.clone()],
            ..Config::default()
        });
        server
            .connect(1, "joiner", vec![off.clone()])
            .expect("name");
        server
            .connect(4, "maker", vec![mine.clone()])
            .expect("name");
        server.handle(4, Message::CreateRoom(settings()));
        let room = server.list(4)[0].id;
        server.take_outbox();
        server.handle(1, Message::JoinRoom { room });
        let (code, text) = refusal(&mut server, 1);
        assert_eq!(code, Refusal::Content);
        assert!(
            text == "you have another version of the host's mods: Test (test.mod) 1.0.0",
            "{text}"
        );

        let mut lobby = Rooms::new(Config {
            titles: vec![edition(&[], Vec::new())],
            ..Config::default()
        });
        lobby.connect(2, "host", vec![mine]).expect("name");
        lobby.connect(3, "joiner", vec![off]).expect("name");
        lobby.create_hosted(2, settings());
        let room = lobby.list(2)[0].id;
        let seen = lobby.list(3);
        assert!(!seen[0].joinable);
        assert_eq!(seen[0].differing, listed.to_vec());
        assert!(seen[0].missing.is_empty());
        lobby.take_outbox();
        lobby.handle(3, Message::JoinRoom { room });
        let (code, text) = refusal(&mut lobby, 3);
        assert_eq!(code, Refusal::Content);
        assert!(text.contains("another version"), "{text}");
    }
}

/// Two copies whose race files agree: the race mounts the one that is the host's file for
/// file, and never the other, whatever order they are searched in.
#[test]
fn a_network_race_mounts_the_hosts_copy_and_never_the_joiners_differing_one() {
    let (_h, host) = folder("mount-host", None);
    let (_j, mine) = folder(
        "mount-joiner",
        Some(("strings/english.toml", "HELLO = \"howdy\"\n")),
    );
    let listed = [entry(&host, Vec::new())];
    let pick = |candidates: &[&oag_mod::Mod]| {
        found(candidates, Identity::Whole, &listed, std::iter::once(&mine))
            .map(|mounted| mounted.iter().map(|m| m.label()).collect::<Vec<_>>())
    };
    assert_eq!(pick(&[&mine, &host]).unwrap(), [host.label()]);
    assert!(pick(&[&mine]).is_err(), "not the host's mod");
    assert!(race_layering(&[&mine], &listed, std::iter::empty()).is_err());
}

/// Every file under `dir` with its bytes.
fn contents(dir: &Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(contents(&path));
        } else {
            out.push((path.clone(), std::fs::read(&path).unwrap()));
        }
    }
    out.sort();
    out
}

/// A server's folder is what it can race: a mod that ships off is there, one that runs code is
/// never mounted, and serving it changes no file.
#[test]
fn a_server_folder_holds_off_mods_never_mounts_code_and_is_left_as_it_was() {
    let root = oag_testdata::scratch::dir("server-folder");
    let off = MANIFEST.replace("[mod]\n", "[mod]\ndefault-enabled = false\n");
    let code = MANIFEST.replace("test.mod", "test.code")
        + "[extension]\nsimulation = true\napi = 1\n[extension.rules]\nmodule = \"ext/r.wasm\"\n";
    for (mod_dir, manifest) in [("off", &off), ("code", &code)] {
        for (name, text) in FILES {
            write(&root.join(mod_dir), name, text);
        }
        write(&root.join(mod_dir), "oag-mod.toml", manifest);
        write(&root.join(mod_dir), "ext/r.wasm", "not run");
    }
    let before = contents(&root);
    let (server, left) =
        oag_net::server_mods::ServerMods::load(&root, oag_net::venue::Venue::Online.modules())
            .unwrap();
    assert_eq!(left.failed, Vec::<String>::new());
    assert_eq!(left.code, ["Test (test.code)"]);
    let ids: Vec<String> = server.race_mods(TITLE).into_iter().map(|m| m.id).collect();
    assert_eq!(ids, ["test.mod"]);
    let code_mod = oag_mod::Mod::open(&root.join("code")).unwrap();
    assert_eq!(server.code_mods(TITLE), [whole_hash(&code_mod)]);
    assert_eq!(contents(&root), before, "serving writes nothing");
}

#[test]
fn a_load_names_another_version_apart_from_a_mod_that_is_not_there() {
    let (_h, host) = folder("missing-host", None);
    let (_j, mine) = folder("missing-mine", Some(("icons/badge.png", "other")));
    let listed = entry(&host, Vec::new());
    let absent = RaceMod {
        id: "test.gone".into(),
        whole: [1; 32],
        ..listed.clone()
    };
    let error = race_layering(&[&mine], &[listed, absent], std::iter::empty()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "you have another version of the race's mods: Test (test.mod) 1.0.0; \
         you do not have the race's mods: Test (test.gone) 1.0.0"
    );
}
