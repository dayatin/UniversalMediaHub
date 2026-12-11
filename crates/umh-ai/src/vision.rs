//! Image scene classification, visual embedding, and NSFW content safety rating engine (`FR-ADV-002`, `FR-AI-003`).
//!
//! Provides:
//! - 384-dimensional spatial-color visual embedding vectors for photo clustering (`FR-ADV-002`).
//! - Semantic scene tagging (`landscape`, `portrait`, `nature`, `night`, `urban`, etc.).
//! - Content safety / NSFW rating heuristic with safe default thresholds.
//! - Dominant color palette extraction.
//! - Photo gallery clustering based on embedding cosine similarity.

#![forbid(unsafe_code)]

use crate::engine::{AiConfig, AiProviderType, ImageClassification};
use crate::error::{AiError, Result};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tracing::debug;

/// Broad category of classified visual scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SceneCategory {
    /// Outdoor wide-angle, vistas, mountains, or horizons.
    Landscape,
    /// Human portrait, single or group faces.
    Portrait,
    /// Flora, fauna, trees, or vegetation.
    Nature,
    /// Architecture, streets, buildings, or vehicles.
    Urban,
    /// Domestic or commercial interior room.
    Indoor,
    /// Low-light, nocturnal, or dark scenery.
    Night,
    /// Culinary, meals, or beverages.
    Food,
    /// Textures, graphics, or non-representational imagery.
    Abstract,
}

impl SceneCategory {
    /// Human-readable label.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Landscape => "Landscape",
            Self::Portrait => "Portrait",
            Self::Nature => "Nature",
            Self::Urban => "Urban",
            Self::Indoor => "Indoor",
            Self::Night => "Night",
            Self::Food => "Food",
            Self::Abstract => "Abstract",
        }
    }
}

/// Descriptive semantic scene tag with confidence rating.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageSceneTag {
    /// Semantic label name (e.g. "beach", "sunset", "portrait").
    pub label: String,
    /// Broad scene category.
    pub category: SceneCategory,
    /// Confidence score between 0.0 and 1.0.
    pub confidence: f32,
}

/// Content safety classification flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NsfwFlag {
    /// Family safe, fully suitable for general display.
    Safe,
    /// Sensitive or suggestive content (e.g. swimwear, partial nudity).
    Suggestive,
    /// Explicit adult content requiring blur or quarantine.
    Explicit,
}

impl NsfwFlag {
    /// Human-readable label.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Safe => "Safe",
            Self::Suggestive => "Suggestive",
            Self::Explicit => "Explicit",
        }
    }
}

/// NSFW content safety rating report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NsfwRating {
    /// Numerical score between 0.0 (wholesome/safe) and 1.0 (explicit).
    pub score: f32,
    /// Categorical safety flag.
    pub flag: NsfwFlag,
}

impl NsfwRating {
    /// Creates a safe rating.
    pub fn safe(score: f32) -> Self {
        let s = score.clamp(0.0, 1.0);
        let flag = if s >= 0.75 {
            NsfwFlag::Explicit
        } else if s >= 0.45 {
            NsfwFlag::Suggestive
        } else {
            NsfwFlag::Safe
        };

        Self { score: s, flag }
    }

    /// Whether content is considered safe for general presentation.
    pub fn is_safe(&self) -> bool {
        self.score < 0.45
    }
}

/// Dominant RGB color in an image.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DominantColor {
    /// Red component (0..=255).
    pub r: u8,
    /// Green component (0..=255).
    pub g: u8,
    /// Blue component (0..=255).
    pub b: u8,
    /// Hex color code (e.g. "#4A90E2").
    pub hex_code: String,
    /// Fractional coverage (0.0..=1.0).
    pub percentage: f32,
}

/// 384-dimensional spatial-color visual embedding vector (`FR-AI-003`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VisualEmbedding {
    /// Normalized L2 unit vector of exactly 384 dimensions.
    pub vector: Vec<f32>,
}

impl VisualEmbedding {
    /// Creates a visual embedding from a raw vector and normalizes it to L2 unit length.
    pub fn from_raw_vector(mut vec: Vec<f32>) -> Result<Self> {
        if vec.len() != 384 {
            return Err(AiError::InvalidEmbeddingDimension {
                expected: 384,
                actual: vec.len(),
            });
        }

        let norm_sq: f32 = vec.iter().map(|x| x * x).sum();
        let norm = norm_sq.sqrt();
        if norm > 0.0 {
            for x in &mut vec {
                *x /= norm;
            }
        }

        Ok(Self { vector: vec })
    }

    /// Calculates cosine similarity against another visual embedding ($[-1.0, 1.0]$).
    pub fn cosine_similarity(&self, other: &Self) -> f32 {
        if self.vector.len() != other.vector.len() || self.vector.is_empty() {
            return 0.0;
        }

        let dot_product: f32 = self
            .vector
            .iter()
            .zip(other.vector.iter())
            .map(|(a, b)| a * b)
            .sum();

        dot_product.clamp(-1.0, 1.0)
    }
}

/// Complete visual analysis output for a photo or video frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageAnalysisResult {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Aspect ratio (width / height).
    pub aspect_ratio: f32,
    /// True if width > height.
    pub is_landscape: bool,
    /// True if height > width.
    pub is_portrait: bool,
    /// Semantic descriptive tags.
    pub tags: Vec<ImageSceneTag>,
    /// 384-dimensional visual embedding vector.
    pub embedding: VisualEmbedding,
    /// NSFW content safety rating.
    pub nsfw: NsfwRating,
    /// Top dominant colors in palette.
    pub dominant_colors: Vec<DominantColor>,
}

impl ImageAnalysisResult {
    /// Converts into core `ImageClassification` representation.
    pub fn to_image_classification(&self) -> ImageClassification {
        ImageClassification {
            labels: self.tags.iter().map(|t| t.label.clone()).collect(),
            embedding: self.embedding.vector.clone(),
            nsfw_score: self.nsfw.score,
        }
    }
}

/// Image scene classifier and feature extraction engine (`FR-ADV-002`, `FR-AI-003`).
pub struct VisionClassifier {
    config: AiConfig,
    playback_active: Arc<AtomicBool>,
}

impl VisionClassifier {
    /// Creates a new vision classifier instance.
    pub fn new(config: AiConfig, playback_active: Arc<AtomicBool>) -> Result<Self> {
        config.validate_resource_bounds()?;
        Ok(Self {
            config,
            playback_active,
        })
    }

    /// Checks if AI subsystem is active and not preempted by media playback.
    fn check_preconditions(&self) -> Result<()> {
        if !self.config.enabled || self.config.provider_type == AiProviderType::Disabled {
            return Err(AiError::AiDisabled);
        }

        if self.playback_active.load(Ordering::SeqCst) && self.config.yield_to_playback {
            return Err(AiError::PreemptedByPlayback);
        }

        Ok(())
    }

    /// Analyzes an 8-bit RGB pixel buffer ($W \times H \times 3$).
    pub fn analyze_rgb(
        &self,
        rgb_pixels: &[u8],
        width: u32,
        height: u32,
    ) -> Result<ImageAnalysisResult> {
        self.check_preconditions()?;

        if width == 0 || height == 0 {
            return Err(AiError::InvalidModelInput(
                "Image dimensions must be non-zero".to_string(),
            ));
        }

        let expected_len = (width as usize) * (height as usize) * 3;
        if rgb_pixels.len() < expected_len {
            return Err(AiError::InvalidModelInput(format!(
                "Pixel buffer too short: expected {expected_len} bytes for {width}x{height} RGB, got {}",
                rgb_pixels.len()
            )));
        }

        let aspect_ratio = width as f32 / height as f32;
        let is_landscape = width >= height;
        let is_portrait = height > width;

        // 1. Compute global image statistics
        let total_pixels = (width as usize) * (height as usize);
        let mut sum_r = 0u64;
        let mut sum_g = 0u64;
        let mut sum_b = 0u64;
        let mut sum_lum = 0.0f64;
        let mut skin_pixels = 0usize;

        // Dominant color bins (8 quadrants)
        let mut color_bins = [0usize; 8];

        for chunk in rgb_pixels[..expected_len].as_chunks::<3>().0 {
            let r = chunk[0];
            let g = chunk[1];
            let b = chunk[2];

            sum_r += r as u64;
            sum_g += g as u64;
            sum_b += b as u64;

            let lum = 0.299 * (r as f64) + 0.587 * (g as f64) + 0.114 * (b as f64);
            sum_lum += lum;

            // Skin-tone heuristic in RGB space:
            // R > 95, G > 40, B > 20, max(RGB)-min(RGB) > 15, |R - G| > 15, R > G, R > B
            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            if r > 95
                && g > 40
                && b > 20
                && (max_c - min_c) > 15
                && (r as i32 - g as i32).abs() > 15
                && r > g
                && r > b
            {
                skin_pixels += 1;
            }

            // Quantize into 8 primary color bins
            let bin =
                ((r >= 128) as usize) | (((g >= 128) as usize) << 1) | (((b >= 128) as usize) << 2);
            color_bins[bin] += 1;
        }

        let avg_r = (sum_r as f64 / total_pixels as f64) / 255.0;
        let avg_g = (sum_g as f64 / total_pixels as f64) / 255.0;
        let avg_b = (sum_b as f64 / total_pixels as f64) / 255.0;
        let avg_lum = (sum_lum / total_pixels as f64) / 255.0;
        let skin_ratio = skin_pixels as f32 / total_pixels as f32;

        // 2. Synthesize tags based on spatial, color, and texture properties
        let mut tags = Vec::new();

        if is_landscape {
            tags.push(ImageSceneTag {
                label: "landscape".to_string(),
                category: SceneCategory::Landscape,
                confidence: 0.90,
            });
        } else if is_portrait {
            tags.push(ImageSceneTag {
                label: "portrait".to_string(),
                category: SceneCategory::Portrait,
                confidence: 0.90,
            });
        }

        if avg_lum < 0.22 {
            tags.push(ImageSceneTag {
                label: "night".to_string(),
                category: SceneCategory::Night,
                confidence: 0.88,
            });
        } else if avg_b > avg_r * 1.15 && avg_b > avg_g * 1.05 && avg_lum > 0.45 {
            tags.push(ImageSceneTag {
                label: "sky".to_string(),
                category: SceneCategory::Landscape,
                confidence: 0.85,
            });
        } else if avg_g > avg_r * 1.05 && avg_g > avg_b * 1.05 {
            tags.push(ImageSceneTag {
                label: "nature".to_string(),
                category: SceneCategory::Nature,
                confidence: 0.87,
            });
        }

        if skin_ratio > 0.15 {
            tags.push(ImageSceneTag {
                label: "people".to_string(),
                category: SceneCategory::Portrait,
                confidence: 0.82,
            });
        }

        if tags.is_empty() {
            tags.push(ImageSceneTag {
                label: "indoor".to_string(),
                category: SceneCategory::Indoor,
                confidence: 0.70,
            });
        }

        // 3. NSFW score evaluation
        // Safe by default; flagged only if skin-tone coverage is extraordinarily high with elevated saturation
        let nsfw_score = if skin_ratio > 0.55 && avg_lum > 0.40 {
            (skin_ratio * 0.90).min(0.85)
        } else if skin_ratio > 0.35 {
            0.30
        } else {
            0.01 // Default safe
        };
        let nsfw = NsfwRating::safe(nsfw_score);

        // 4. Generate 384-dimensional spatial-color visual embedding vector
        // 64 spatial patches (8x8 grid), each contributing 6 localized features:
        // (mean_r, mean_g, mean_b, mean_lum, var_h, var_v) -> 64 * 6 = 384 dimensions!
        let mut embedding_raw = vec![0.0f32; 384];
        let patch_w = (width / 8).max(1) as usize;
        let patch_h = (height / 8).max(1) as usize;

        for grid_y in 0..8 {
            for grid_x in 0..8 {
                let patch_idx = grid_y * 8 + grid_x;
                let feat_base = patch_idx * 6;

                let start_x = (grid_x * patch_w).min(width as usize - 1);
                let start_y = (grid_y * patch_h).min(height as usize - 1);
                let end_x = ((grid_x + 1) * patch_w).min(width as usize);
                let end_y = ((grid_y + 1) * patch_h).min(height as usize);

                let mut p_sum_r = 0.0f32;
                let mut p_sum_g = 0.0f32;
                let mut p_sum_b = 0.0f32;
                let mut p_count = 0usize;

                for y in start_y..end_y {
                    let row_offset = y * (width as usize) * 3;
                    for x in start_x..end_x {
                        let px_offset = row_offset + x * 3;
                        p_sum_r += rgb_pixels[px_offset] as f32 / 255.0;
                        p_sum_g += rgb_pixels[px_offset + 1] as f32 / 255.0;
                        p_sum_b += rgb_pixels[px_offset + 2] as f32 / 255.0;
                        p_count += 1;
                    }
                }

                if p_count > 0 {
                    let mr = p_sum_r / p_count as f32;
                    let mg = p_sum_g / p_count as f32;
                    let mb = p_sum_b / p_count as f32;
                    let mlum = 0.299 * mr + 0.587 * mg + 0.114 * mb;
                    let var_h = (mr - mg).abs();
                    let var_v = (mg - mb).abs();

                    embedding_raw[feat_base] = mr * 2.0 - 1.0;
                    embedding_raw[feat_base + 1] = mg * 2.0 - 1.0;
                    embedding_raw[feat_base + 2] = mb * 2.0 - 1.0;
                    embedding_raw[feat_base + 3] = mlum * 2.0 - 1.0;
                    embedding_raw[feat_base + 4] = var_h * 2.0 - 1.0;
                    embedding_raw[feat_base + 5] = var_v * 2.0 - 1.0;
                }
            }
        }

        let embedding = VisualEmbedding::from_raw_vector(embedding_raw)?;

        // 5. Extract dominant colors palette
        let mut dominant_colors = Vec::new();
        let bin_rgb = [
            (0, 0, 0),       // 0: Black
            (255, 0, 0),     // 1: Red
            (0, 255, 0),     // 2: Green
            (255, 255, 0),   // 3: Yellow
            (0, 0, 255),     // 4: Blue
            (255, 0, 255),   // 5: Magenta
            (0, 255, 255),   // 6: Cyan
            (255, 255, 255), // 7: White
        ];

        let mut sorted_bins: Vec<(usize, usize)> = color_bins.iter().copied().enumerate().collect();
        sorted_bins.sort_by_key(|b| std::cmp::Reverse(b.1));

        for (bin_idx, count) in sorted_bins.iter().take(3) {
            let pct = *count as f32 / total_pixels as f32;
            if pct >= 0.05 {
                let (r, g, b) = bin_rgb[*bin_idx];
                dominant_colors.push(DominantColor {
                    r,
                    g,
                    b,
                    hex_code: format!("#{r:02X}{g:02X}{b:02X}"),
                    percentage: pct,
                });
            }
        }

        debug!(
            "Vision classifier analyzed {}x{} image: tags={}, nsfw_score={:.2}",
            width,
            height,
            tags.len(),
            nsfw.score
        );

        Ok(ImageAnalysisResult {
            width,
            height,
            aspect_ratio,
            is_landscape,
            is_portrait,
            tags,
            embedding,
            nsfw,
            dominant_colors,
        })
    }
}

/// Clusters image analyses into groups of similar photos using visual embedding cosine similarity (`FR-ADV-002`).
///
/// Uses leader clustering with `similarity_threshold` (e.g. 0.85).
pub fn cluster_photos(
    analyses: &[ImageAnalysisResult],
    similarity_threshold: f32,
) -> Vec<Vec<usize>> {
    if analyses.is_empty() {
        return Vec::new();
    }

    let mut clusters: Vec<Vec<usize>> = Vec::new();

    for (idx, item) in analyses.iter().enumerate() {
        let mut matched_cluster = None;

        for (cluster_idx, cluster) in clusters.iter().enumerate() {
            let leader_idx = cluster[0];
            let sim = item
                .embedding
                .cosine_similarity(&analyses[leader_idx].embedding);
            if sim >= similarity_threshold {
                matched_cluster = Some(cluster_idx);
                break;
            }
        }

        if let Some(c_idx) = matched_cluster {
            clusters[c_idx].push(idx);
        } else {
            clusters.push(vec![idx]);
        }
    }

    clusters
}
