//! Silnik haftu Nuitori — bez interfejsu (Tauri): obraz / SVG → obiekty, ściegi, PES.

pub mod checks;
pub mod fixes;
#[cfg(test)]
mod fuzz;
pub mod design;
pub mod formats;
pub mod inkstitch;
pub mod fill;
pub mod motif;
pub mod objects;
pub mod pes;
pub mod photo;
pub mod project;
pub mod regions;
pub mod render;
pub mod route;
pub mod sampler;
pub mod select;
pub mod shapes;
pub mod template;
pub mod threads;
pub mod vector;
