//! `n3ds-packer <image>:<archive> <track.vex> <out.pack> [--psp]`: one pack of the console
//! data folder ([`n3ds_packer::pack_model`]).

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    n3ds_packer::pack_model(&args, &n3ds_packer::Folder(std::path::PathBuf::new()))
}
