// Signal declares `links = "signal"`, so that a Cargo graph holds one Signal,
// and Cargo requires a build script of every crate that declares `links`.
// The script does nothing: the generated projections are checked against
// their Logos sources by the Nix gate.
fn main() {}
