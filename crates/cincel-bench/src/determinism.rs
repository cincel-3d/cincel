//! Determinism: the same script gives the same bytes. Two fresh sessions must export identical GLB
//! and STL; the hashes let other platforms (and the WebAssembly build) be compared to this one.

use crate::corpus::SCRIPTS;
use cincel_export::{GlbOptions, write_glb, write_stl};
use cincel_kernel::Resolution;
use cincel_scene::Units;
use cincel_script::run_script;
use cincel_session::Session;
use sha2::{Digest, Sha256};

pub struct Fingerprint {
    pub name: &'static str,
    pub is_repeatable: bool,
    pub glb_sha256: String,
    pub stl_sha256: String,
}

fn exports(script: &str) -> (Vec<u8>, Vec<u8>) {
    let mut session = Session::new(Units::Millimeter, Resolution::default());
    run_script(&mut session, script).expect("corpus script runs");
    let scene = session.scene().expect("scene of a run session");
    let glb = write_glb(&scene, &GlbOptions::default()).expect("corpus exports").bytes;
    (glb, write_stl(&scene).expect("corpus exports"))
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn measure() -> Vec<Fingerprint> {
    SCRIPTS
        .iter()
        .map(|&(name, script)| {
            let (first, second) = (exports(script), exports(script));
            Fingerprint { name, is_repeatable: first == second, glb_sha256: hex(&first.0), stl_sha256: hex(&first.1) }
        })
        .collect()
}
