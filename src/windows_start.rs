//! What `main` does on Windows before the window opens, so that no library
//! is loaded from the folder the app was started in. Unix looks for none
//! there.

use std::env;
use std::path::{Path, PathBuf};

use eframe::egui_wgpu::WgpuSetup;
use eframe::wgpu::{self, Backends, Dx12Compiler};

/// Leaves the working directory and keeps wgpu from looking for libraries
/// this app does not ship. Call it once every relative path given at launch
/// is absolute.
pub fn harden(options: &mut eframe::WgpuConfiguration) {
    let system = system_folder(env::var_os("SystemRoot").map(PathBuf::from));
    let own = env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    // Windows already looks in the executable's folder before any other, so
    // working there adds no place a library could come from.
    let folders: Vec<PathBuf> = own.into_iter().chain(system.clone()).collect();
    cthulhu_git::git::leave_start_directory(&folders);
    if let WgpuSetup::CreateNew(setup) = &mut options.wgpu_setup {
        let vulkan = system.is_some_and(|folder| folder.join("vulkan-1.dll").is_file());
        let chosen = Backends::from_env().is_some();
        limit_libraries(&mut setup.instance_descriptor, vulkan, chosen);
    }
}

/// `%SystemRoot%\System32`. A relative root would name a folder inside the
/// working directory.
fn system_folder(root: Option<PathBuf>) -> Option<PathBuf> {
    root.filter(|root| root.is_absolute())
        .map(|root| root.join("System32"))
}

/// wgpu looks for `dxcompiler.dll` and `vulkan-1.dll` by name, which ends in
/// every folder of `PATH`. This app ships neither: the compiler Windows has
/// is used, and Vulkan only when its loader is installed with the system.
/// What `WGPU_DX12_COMPILER` or `WGPU_BACKEND` (`chosen`) asks for stays.
fn limit_libraries(descriptor: &mut wgpu::InstanceDescriptor, vulkan: bool, chosen: bool) {
    let compiler = &mut descriptor.backend_options.dx12.shader_compiler;
    if matches!(compiler, Dx12Compiler::Auto) {
        *compiler = Dx12Compiler::Fxc;
    }
    if !vulkan && !chosen {
        descriptor.backends.remove(Backends::VULKAN);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wgpu_looks_for_no_library_on_path() {
        let all = Backends::PRIMARY | Backends::GL;
        let without = all - Backends::VULKAN;
        // (case, compiler asked for, Vulkan installed, backends chosen,
        // whether FXC is used, backends left)
        let cases = [
            ("no Vulkan", Dx12Compiler::Auto, false, false, true, without),
            ("Vulkan", Dx12Compiler::Auto, true, false, true, all),
            ("chosen", Dx12Compiler::Auto, false, true, true, all),
            (
                "DXC asked for",
                Dx12Compiler::default_dynamic_dxc(),
                true,
                false,
                false,
                all,
            ),
        ];
        for case @ (_, compiler, vulkan, chosen, fxc, left) in &cases {
            let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
            descriptor.backends = all;
            descriptor.backend_options.dx12.shader_compiler = compiler.clone();
            limit_libraries(&mut descriptor, *vulkan, *chosen);
            let used = &descriptor.backend_options.dx12.shader_compiler;
            assert_eq!(matches!(used, Dx12Compiler::Fxc), *fxc, "{case:?}");
            assert_eq!(descriptor.backends, *left, "{case:?}");
        }
    }

    #[test]
    fn the_system_folder_is_absolute() {
        let root = PathBuf::from(if cfg!(windows) { r"C:\Windows" } else { "/w" });
        for (given, folder) in [
            (Some(root.clone()), Some(root.join("System32"))),
            (Some(PathBuf::from("Windows")), None),
            (Some(PathBuf::from(r"\Windows")), None),
            (None, None),
        ] {
            assert_eq!(system_folder(given.clone()), folder, "{given:?}");
        }
    }
}
