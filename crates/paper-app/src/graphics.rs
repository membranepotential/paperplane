//! What the program draws with: the graphics API and the adapter, in words a
//! player can read, and whether the adapter is a software renderer.
//!
//! The shells fill it from `wgpu::AdapterInfo` once the GPU is connected and
//! hand it to the core with `Core::set_graphics`. The About panel names it,
//! the warning line appears for a software renderer, and in the browser the
//! test interface reports it.

pub mod faults;

use paper_render::Quality;

/// The graphics API a frame goes through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Api {
    WebGpu,
    WebGl2,
    Vulkan,
    Metal,
    Direct3D12,
    OpenGl,
    /// wgpu's backend that draws nothing, for tests without a GPU.
    Noop,
}

impl Api {
    /// The API of `backend`. wgpu's GL backend is WebGL2 in the browser and
    /// OpenGL natively.
    pub fn of(backend: wgpu::Backend) -> Api {
        match backend {
            wgpu::Backend::BrowserWebGpu => Api::WebGpu,
            wgpu::Backend::Gl if cfg!(target_arch = "wasm32") => Api::WebGl2,
            wgpu::Backend::Gl => Api::OpenGl,
            wgpu::Backend::Vulkan => Api::Vulkan,
            wgpu::Backend::Metal => Api::Metal,
            wgpu::Backend::Dx12 => Api::Direct3D12,
            wgpu::Backend::Noop => Api::Noop,
        }
    }

    /// The API's name as players know it.
    pub fn name(self) -> &'static str {
        match self {
            Api::WebGpu => "WebGPU",
            Api::WebGl2 => "WebGL2",
            Api::Vulkan => "Vulkan",
            Api::Metal => "Metal",
            Api::Direct3D12 => "Direct3D 12",
            Api::OpenGl => "OpenGL",
            Api::Noop => "no graphics API",
        }
    }
}

/// The adapter the program draws with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Graphics {
    pub api: Api,
    /// The adapter's name, such as "NVIDIA GeForce GTX 1650". Empty where
    /// the browser does not tell it.
    pub adapter: String,
    /// True if the adapter draws on the processor instead of a graphics
    /// card: SwiftShader, llvmpipe, lavapipe, a WebGPU fallback adapter.
    pub software: bool,
}

/// Words in an adapter's name that mark a software renderer.
const SOFTWARE_NAMES: [&str; 6] =
    ["swiftshader", "llvmpipe", "lavapipe", "softpipe", "microsoft basic render", "mesa offscreen"];

impl Graphics {
    /// From what wgpu reports. WebGPU in Chromium reports no name; the
    /// browser shell adds one with [`Graphics::with_name`].
    pub fn from_info(info: &wgpu::AdapterInfo) -> Graphics {
        let adapter = tidy_name(&info.name);
        let software = info.device_type == wgpu::DeviceType::Cpu || is_software_name(&info.name);
        Graphics { api: Api::of(info.backend), adapter, software }
    }

    /// Fills in the adapter's name where wgpu had none, and marks the
    /// adapter as software if the name says so.
    pub fn with_name(self, name: &str) -> Graphics {
        if !self.adapter.is_empty() {
            return self;
        }
        Graphics { software: self.software || is_software_name(name), adapter: tidy_name(name), ..self }
    }

    /// How much work the window's renderer spends on each pixel with this
    /// adapter: [`Quality::Low`] on a software renderer, which shades every
    /// pixel on the processor, and [`Quality::High`] on a graphics card.
    /// The rule knows the adapter's kind only; it does not measure frames.
    pub fn quality(&self) -> Quality {
        if self.software { Quality::Low } else { Quality::High }
    }
}

fn is_software_name(name: &str) -> bool {
    let name = name.to_lowercase();
    SOFTWARE_NAMES.iter().any(|word| name.contains(word))
}

/// An adapter's name without the wrapping of ANGLE, the layer that runs
/// WebGL in Chromium on top of another API:
///
/// - `ANGLE (NVIDIA, Vulkan 1.4.357 (NVIDIA NVIDIA GeForce GTX 1650 (0x00001F91)), NVIDIA)` becomes
///   `NVIDIA GeForce GTX 1650`;
/// - `ANGLE (Intel, Mesa Intel(R) UHD Graphics 630 (CFL GT2), OpenGL 4.6)` becomes
///   `Mesa Intel(R) UHD Graphics 630 (CFL GT2)`.
///
/// Any other name stays as it is, trimmed.
pub fn tidy_name(name: &str) -> String {
    let name = name.trim();
    let Some(inner) = name.strip_prefix("ANGLE (").and_then(|rest| rest.strip_suffix(')')) else {
        return name.to_owned();
    };
    // ANGLE writes "vendor, renderer, driver"; the renderer may hold commas
    // inside brackets.
    let parts = split_top_level(inner);
    let Some(renderer) = parts.get(1).map(|part| part.trim()) else { return name.to_owned() };
    // On Vulkan the renderer is "Vulkan <version> (<device>)".
    let device = match renderer.strip_prefix("Vulkan ") {
        Some(rest) => rest.find('(').and_then(|open| rest[open + 1..].strip_suffix(')')).unwrap_or(rest),
        None => renderer,
    };
    // Drop the PCI id, such as " (0x00001F91)", and what follows it.
    let device = device.find(" (0x").map_or(device, |at| &device[..at]).trim();
    // Vulkan names repeat the vendor: "NVIDIA NVIDIA GeForce".
    let mut words = device.split(' ');
    let deduplicated = match (words.next(), words.next()) {
        (Some(first), Some(second)) if first == second => device[first.len()..].trim(),
        _ => device,
    };
    if deduplicated.is_empty() { name.to_owned() } else { deduplicated.to_owned() }
}

/// `text` split at the commas that are not inside brackets.
fn split_top_level(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0_i32, 0);
    for (at, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&text[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

/// The name of a WebGPU adapter in a browser that tells only its vendor and
/// architecture, such as Chromium: `nvidia` and `turing` become
/// `NVIDIA Turing`. `description` wins when the browser gives one.
pub fn webgpu_name(vendor: &str, architecture: &str, description: &str) -> String {
    if !description.trim().is_empty() {
        return description.trim().to_owned();
    }
    let vendor = match vendor.trim() {
        "nvidia" => "NVIDIA".to_owned(),
        "amd" | "ati" => "AMD".to_owned(),
        "arm" => "Arm".to_owned(),
        other => capitalised(other),
    };
    [vendor, capitalised(architecture.trim())].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

fn capitalised(word: &str) -> String {
    let mut characters = word.chars();
    characters.next().map(|first| first.to_uppercase().chain(characters).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_software_renderer_draws_at_low_quality_and_a_graphics_card_at_high() {
        let card =
            Graphics::from_info(&info("NVIDIA GeForce GTX 1650", wgpu::DeviceType::DiscreteGpu, wgpu::Backend::Vulkan));
        let processor = Graphics::from_info(&info(
            "llvmpipe (LLVM 19.1.7, 256 bits)",
            wgpu::DeviceType::Cpu,
            wgpu::Backend::Vulkan,
        ));
        let unnamed = Graphics::from_info(&info("", wgpu::DeviceType::Other, wgpu::Backend::BrowserWebGpu));
        assert_eq!(card.quality(), Quality::High);
        assert_eq!(processor.quality(), Quality::Low);
        assert_eq!(unnamed.clone().quality(), Quality::High);
        assert_eq!(unnamed.with_name("SwiftShader").quality(), Quality::Low, "the name the browser adds counts");
    }

    fn info(name: &str, device_type: wgpu::DeviceType, backend: wgpu::Backend) -> wgpu::AdapterInfo {
        wgpu::AdapterInfo {
            name: name.to_owned(),
            vendor: 0,
            device: 0,
            device_type,
            device_pci_bus_id: String::new(),
            driver: String::new(),
            driver_info: String::new(),
            backend,
            subgroup_min_size: 0,
            subgroup_max_size: 0,
            transient_saves_memory: None,
            limit_bucket: None,
        }
    }

    #[test]
    fn angle_names_become_the_device() {
        let nvidia = "ANGLE (NVIDIA, Vulkan 1.4.357 (NVIDIA NVIDIA GeForce GTX 1650 (0x00001F91)), NVIDIA)";
        assert_eq!(tidy_name(nvidia), "NVIDIA GeForce GTX 1650");
        let intel = "ANGLE (Intel, Mesa Intel(R) UHD Graphics 630 (CFL GT2), OpenGL 4.6)";
        assert_eq!(tidy_name(intel), "Mesa Intel(R) UHD Graphics 630 (CFL GT2)");
        let swiftshader =
            "ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (Subzero) (0x0000C0DE)), SwiftShader driver)";
        assert_eq!(tidy_name(swiftshader), "SwiftShader Device (Subzero)");
        let windows = "ANGLE (NVIDIA, NVIDIA GeForce GTX 1650 (0x00001F91) Direct3D11 vs_5_0 ps_5_0, D3D11)";
        assert_eq!(tidy_name(windows), "NVIDIA GeForce GTX 1650");
        assert_eq!(tidy_name(" NVIDIA GeForce GTX 1650 "), "NVIDIA GeForce GTX 1650");
        assert_eq!(tidy_name("ANGLE (odd)"), "ANGLE (odd)", "an unknown form stays");
    }

    #[test]
    fn software_renderers_are_recognised_by_type_or_name() {
        let gl = |name: &str| Graphics::from_info(&info(name, wgpu::DeviceType::Other, wgpu::Backend::Gl));
        assert!(
            gl("ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (Subzero) (0x0000C0DE)), SwiftShader driver)").software
        );
        assert!(gl("llvmpipe (LLVM 19.1.7, 256 bits)").software);
        assert!(!gl("ANGLE (NVIDIA, Vulkan 1.4.357 (NVIDIA NVIDIA GeForce GTX 1650 (0x00001F91)), NVIDIA)").software);
        // A WebGPU fallback adapter: wgpu reports it as a CPU, without a name.
        let fallback = Graphics::from_info(&info("", wgpu::DeviceType::Cpu, wgpu::Backend::BrowserWebGpu));
        assert_eq!((fallback.api, fallback.software), (Api::WebGpu, true));
        // Chromium names its SwiftShader WebGPU adapter only by architecture.
        let unnamed = Graphics::from_info(&info("", wgpu::DeviceType::Other, wgpu::Backend::BrowserWebGpu));
        let named = unnamed.with_name(&webgpu_name("google", "swiftshader", ""));
        assert_eq!(named.adapter, "Google Swiftshader");
        assert!(named.software);
    }

    #[test]
    fn webgpu_names_come_from_vendor_and_architecture() {
        assert_eq!(webgpu_name("nvidia", "turing", ""), "NVIDIA Turing");
        assert_eq!(webgpu_name("intel", "", ""), "Intel");
        assert_eq!(webgpu_name("nvidia", "turing", "NVIDIA GeForce GTX 1650"), "NVIDIA GeForce GTX 1650");
        assert_eq!(webgpu_name("", "", ""), "");
    }
}
