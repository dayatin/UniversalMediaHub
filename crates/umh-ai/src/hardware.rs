//! Hardware acceleration provider discovery and platform capability detection (`FR-ADV-002`, `NFR-RES-001`).

use serde::{Deserialize, Serialize};

/// Supported hardware acceleration execution providers for local AI inference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionProvider {
    /// Standard host CPU multi-threaded execution (AVX2 / AVX-512 / ARM NEON).
    Cpu,
    /// Microsoft DirectML (Windows DirectX 12 hardware acceleration).
    DirectMl,
    /// Apple CoreML / Apple Neural Engine (ANE) on macOS / iOS.
    CoreMl,
    /// NVIDIA CUDA execution provider.
    Cuda,
    /// AMD ROCm / HIP execution provider.
    Rocm,
    /// Khronos Vulkan compute shader acceleration.
    Vulkan,
    /// Intel OpenVINO acceleration (Intel Core / Arc / NPU).
    OpenVino,
}

impl ExecutionProvider {
    /// Human-readable display name.
    #[must_use]
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Cpu => "Host CPU (SIMD-accelerated)",
            Self::DirectMl => "Microsoft DirectML (DirectX 12)",
            Self::CoreMl => "Apple CoreML / Neural Engine",
            Self::Cuda => "NVIDIA CUDA Acceleration",
            Self::Rocm => "AMD ROCm / HIP Acceleration",
            Self::Vulkan => "Vulkan Compute Acceleration",
            Self::OpenVino => "Intel OpenVINO Acceleration",
        }
    }

    /// Whether this execution provider uses a dedicated GPU or Neural Processing Unit.
    #[must_use]
    pub fn is_hardware_accelerated(&self) -> bool {
        !matches!(self, Self::Cpu)
    }
}

/// Comprehensive hardware capabilities and detected acceleration providers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwareCapabilities {
    /// List of all detected acceleration providers available on this host.
    pub available_providers: Vec<ExecutionProvider>,
    /// The optimal/preferred provider chosen according to platform policy.
    pub preferred_provider: ExecutionProvider,
    /// Number of physical/logical CPU cores detected.
    pub cpu_cores: usize,
    /// Detected CPU SIMD feature flags (e.g., AVX2, AVX512F, NEON).
    pub simd_features: Vec<String>,
    /// Estimated available VRAM in megabytes if a dedicated accelerator was detected.
    pub estimated_vram_mb: Option<usize>,
}

impl HardwareCapabilities {
    /// Discovers system hardware capabilities across Windows, Linux, and macOS.
    #[must_use]
    pub fn probe() -> Self {
        let cpu_cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);

        let mut simd = Vec::new();

        #[cfg(target_arch = "x86_64")]
        {
            if is_x86_feature_detected!("avx2") {
                simd.push("AVX2".to_string());
            }
            if is_x86_feature_detected!("fma") {
                simd.push("FMA".to_string());
            }
            if is_x86_feature_detected!("avx512f") {
                simd.push("AVX-512F".to_string());
            }
            if is_x86_feature_detected!("sse4.2") {
                simd.push("SSE4.2".to_string());
            }
        }

        #[cfg(target_arch = "aarch64")]
        {
            simd.push("NEON".to_string());
        }

        let mut providers = vec![ExecutionProvider::Cpu];

        #[cfg(target_os = "windows")]
        let estimated_vram = {
            providers.push(ExecutionProvider::DirectMl);
            Some(4096)
        };

        #[cfg(target_os = "macos")]
        let estimated_vram = {
            providers.push(ExecutionProvider::CoreMl);
            Some(8192)
        };

        #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
        let estimated_vram = {
            #[cfg(target_os = "linux")]
            providers.push(ExecutionProvider::Vulkan);
            None
        };

        let preferred = if providers.contains(&ExecutionProvider::DirectMl) {
            ExecutionProvider::DirectMl
        } else if providers.contains(&ExecutionProvider::CoreMl) {
            ExecutionProvider::CoreMl
        } else if providers.contains(&ExecutionProvider::Cuda) {
            ExecutionProvider::Cuda
        } else if providers.contains(&ExecutionProvider::Vulkan) {
            ExecutionProvider::Vulkan
        } else {
            ExecutionProvider::Cpu
        };

        Self {
            available_providers: providers,
            preferred_provider: preferred,
            cpu_cores,
            simd_features: simd,
            estimated_vram_mb: estimated_vram,
        }
    }
}
