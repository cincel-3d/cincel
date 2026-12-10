//! Builds a small two-part scene by hand and writes it as GLB and STL into `examples/out/`, for
//! checking with external tools (Khronos glTF Validator, engine importers, slicers).

mod shapes;

use cincel_export::{GlbOptions, write_glb, write_stl};
use std::error::Error;
use std::fs;
use std::path::Path;

const GLB_FILE_NAME: &str = "two_parts.glb";
const STL_FILE_NAME: &str = "two_parts.stl";

fn main() -> Result<(), Box<dyn Error>> {
    let scene = shapes::two_part_scene();
    let output_directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples").join("out");
    fs::create_dir_all(&output_directory)?;

    let outputs =
        [(GLB_FILE_NAME, write_glb(&scene, &GlbOptions::default())?.bytes), (STL_FILE_NAME, write_stl(&scene)?)];
    for (file_name, bytes) in outputs {
        let path = output_directory.join(file_name);
        fs::write(&path, &bytes)?;
        println!("wrote {} ({} bytes)", path.display(), bytes.len());
    }
    Ok(())
}
