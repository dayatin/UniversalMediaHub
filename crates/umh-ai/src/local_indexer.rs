//! Local photo analysis pipeline combining decoded pixels, optional ONNX models,
//! facial region clustering, object tagging, and semantic embeddings (`Subphase 4.2.1`).
//!
//! Strictly local execution: never opens external sockets or performs cloud telemetry.

#![forbid(unsafe_code)]

use crate::embeddings::LocalEmbeddingRuntime;
use crate::engine::AiConfig;
use crate::error::{AiError, Result};
use crate::face::{normalize_embedding, DetectedFace, FaceBoundingBox};
use crate::governor::AiResourceGovernor;
use crate::onnx_runtime::{OnnxSession, OnnxTensor};
use crate::vision::{ImageSceneTag, SceneCategory, VisionClassifier};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// Scene vocabulary paired with local ONNX logit output indices (`vision_scene.onnx`).
pub const ONNX_SCENE_LABELS: &[(&str, SceneCategory)] = &[
    ("beach", SceneCategory::Landscape),
    ("forest", SceneCategory::Nature),
    ("mountain", SceneCategory::Landscape),
    ("sunset", SceneCategory::Landscape),
    ("city", SceneCategory::Urban),
    ("night", SceneCategory::Night),
    ("portrait", SceneCategory::Portrait),
    ("food", SceneCategory::Food),
    ("indoor", SceneCategory::Indoor),
    ("dog", SceneCategory::Nature),
];

/// Consolidated local AI extraction output for one photo.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalPhotoAiExtraction {
    /// Photo identifier.
    pub photo_id: String,
    /// Descriptive semantic caption combining object tags and metadata hint.
    pub caption: String,
    /// Semantic & object tags with confidence scores.
    pub tags: Vec<ImageSceneTag>,
    /// 384-dimensional normalized semantic vector embedding.
    pub semantic_embedding: Vec<f32>,
    /// Detected facial bounding boxes paired with 128-D normalized embeddings.
    pub faces: Vec<DetectedFace>,
    /// Execution engine provenance (`"onnx+vision"` or `"local-vision"`).
    pub engine_mode: String,
}

/// Decodes any local JPEG/PNG/WebP/HEIC image via bounded `ffmpeg` subprocess into `224x224` RGB24 bytes.
/// Runs 100% locally on disk files with zero outbound network access.
pub async fn decode_photo_rgb24(path: &Path, target_size: u32) -> Result<(Vec<u8>, u32, u32)> {
    let size = target_size.clamp(64, 320);
    let vf = format!(
        "scale={size}:{size}:force_original_aspect_ratio=decrease,pad={size}:{size}:(ow-iw)/2:(oh-ih)/2:color=black"
    );
    let mut cmd = tokio::process::Command::new("ffmpeg");
    cmd.arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-i")
        .arg(path)
        .arg("-frames:v")
        .arg("1")
        .arg("-vf")
        .arg(&vf)
        .arg("-f")
        .arg("rawvideo")
        .arg("-pix_fmt")
        .arg("rgb24")
        .arg("pipe:1")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);

    let out = tokio::time::timeout(std::time::Duration::from_secs(6), cmd.output())
        .await
        .map_err(|_| AiError::InferenceFailed {
            reason: "FFmpeg photo decode timed out".into(),
        })?
        .map_err(|e| AiError::InferenceFailed {
            reason: format!("FFmpeg decode failed: {e}"),
        })?;

    let expected = (size as usize) * (size as usize) * 3;
    if !out.status.success() || out.stdout.len() < expected {
        return Err(AiError::InferenceFailed {
            reason: format!("Failed to decode RGB pixels from {}", path.display()),
        });
    }
    Ok((out.stdout[..expected].to_vec(), size, size))
}

fn is_skin_pixel(r: u8, g: u8, b: u8) -> bool {
    let max_c = r.max(g).max(b);
    let min_c = r.min(g).min(b);
    // Exclude bright yellow/cream sand highlights (`r > 220 && g > 205`) while keeping diverse skin tones
    !(r > 220 && g > 205)
        && r > 95
        && g > 40
        && b > 20
        && (max_c - min_c) > 18
        && (i32::from(r) - i32::from(g)) > 18
        && r > g
        && r > b
}

/// Detects facial candidate bounding boxes using spatial skin-region connected components
/// and extracts 128-D embeddings (running `face_embed.onnx` if present in `model_dir`).
pub fn extract_local_faces(
    photo_id: &str,
    rgb_pixels: &[u8],
    width: u32,
    height: u32,
    face_onnx: Option<&OnnxSession>,
) -> Vec<DetectedFace> {
    if width < 16 || height < 16 || rgb_pixels.len() < (width as usize) * (height as usize) * 3 {
        return Vec::new();
    }

    let gx = 16usize;
    let gy = 16usize;
    let cw = (width as usize / gx).max(1);
    let ch = (height as usize / gy).max(1);
    let mut cell_skin = vec![false; gx * gy];

    for cy in 0..gy {
        for cx in 0..gx {
            let mut count = 0usize;
            let mut hits = 0usize;
            let y0 = cy * ch;
            let y1 = ((cy + 1) * ch).min(height as usize);
            let x0 = cx * cw;
            let x1 = ((cx + 1) * cw).min(width as usize);
            for y in y0..y1 {
                for x in x0..x1 {
                    let off = (y * (width as usize) + x) * 3;
                    if is_skin_pixel(rgb_pixels[off], rgb_pixels[off + 1], rgb_pixels[off + 2]) {
                        hits += 1;
                    }
                    count += 1;
                }
            }
            if count > 0 && (hits as f32 / count as f32) >= 0.42 {
                cell_skin[cy * gx + cx] = true;
            }
        }
    }

    // BFS connected-component extraction across active face cells
    let mut visited = vec![false; gx * gy];
    let mut faces = Vec::new();
    for sy in 0..gy {
        for sx in 0..gx {
            let start = sy * gx + sx;
            if !cell_skin[start] || visited[start] {
                continue;
            }
            let mut stack = vec![(sx, sy)];
            visited[start] = true;
            let (mut min_x, mut max_x, mut min_y, mut max_y) = (sx, sx, sy, sy);
            let mut area_cells = 0usize;

            while let Some((cx, cy)) = stack.pop() {
                area_cells += 1;
                min_x = min_x.min(cx);
                max_x = max_x.max(cx);
                min_y = min_y.min(cy);
                max_y = max_y.max(cy);

                for dy in -1isize..=1 {
                    for dx in -1isize..=1 {
                        let nx = cx as isize + dx;
                        let ny = cy as isize + dy;
                        if nx >= 0 && nx < gx as isize && ny >= 0 && ny < gy as isize {
                            let ni = (ny as usize) * gx + (nx as usize);
                            if cell_skin[ni] && !visited[ni] {
                                visited[ni] = true;
                                stack.push((nx as usize, ny as usize));
                            }
                        }
                    }
                }
            }

            // Require plausible face region size (at least 2 cells, <= 60% of frame)
            if !(2..=(gx * gy * 3 / 5)).contains(&area_cells) {
                continue;
            }

            let bbox = FaceBoundingBox {
                x: min_x as f32 / gx as f32,
                y: min_y as f32 / gy as f32,
                width: (max_x - min_x + 1) as f32 / gx as f32,
                height: (max_y - min_y + 1) as f32 / gy as f32,
            };

            let embedding = if let Some(session) = face_onnx {
                extract_face_onnx_embedding(rgb_pixels, width, height, &bbox, session)
            } else {
                extract_face_patch_descriptor(rgb_pixels, width, height, &bbox)
            };

            let idx = faces.len() + 1;
            faces.push(DetectedFace {
                face_id: format!("face_{photo_id}_{idx}"),
                photo_id: photo_id.to_string(),
                bounding_box: bbox,
                embedding,
                confidence: (0.72 + (area_cells as f32 / 32.0).min(0.24)).clamp(0.7, 0.98),
            });
            if faces.len() >= 8 {
                break;
            }
        }
    }

    faces
}

fn extract_face_patch_descriptor(
    rgb_pixels: &[u8],
    width: u32,
    height: u32,
    bbox: &FaceBoundingBox,
) -> Vec<f32> {
    // 4x4 spatial face sub-grid x 8 color/gradient features = 128-D normalized descriptor
    let mut vec = vec![0.0f32; 128];
    let x0 = ((bbox.x * width as f32) as usize).min(width as usize - 1);
    let y0 = ((bbox.y * height as f32) as usize).min(height as usize - 1);
    let bw = ((bbox.width * width as f32) as usize).max(4);
    let bh = ((bbox.height * height as f32) as usize).max(4);

    for gy in 0..4 {
        for gx in 0..4 {
            let px0 = (x0 + (gx * bw) / 4).min(width as usize - 1);
            let py0 = (y0 + (gy * bh) / 4).min(height as usize - 1);
            let px1 = (x0 + ((gx + 1) * bw) / 4).min(width as usize).max(px0 + 1);
            let py1 = (y0 + ((gy + 1) * bh) / 4).min(height as usize).max(py0 + 1);

            let mut sr = 0.0f32;
            let mut sg = 0.0f32;
            let mut sb = 0.0f32;
            let mut cnt = 0usize;
            for y in py0..py1 {
                for x in px0..px1 {
                    let off = (y * (width as usize) + x) * 3;
                    sr += rgb_pixels[off] as f32 / 255.0;
                    sg += rgb_pixels[off + 1] as f32 / 255.0;
                    sb += rgb_pixels[off + 2] as f32 / 255.0;
                    cnt += 1;
                }
            }
            let c = cnt.max(1) as f32;
            let mr = sr / c;
            let mg = sg / c;
            let mb = sb / c;
            let lum = 0.299 * mr + 0.587 * mg + 0.114 * mb;
            let base = (gy * 4 + gx) * 8;
            vec[base] = mr;
            vec[base + 1] = mg;
            vec[base + 2] = mb;
            vec[base + 3] = lum;
            vec[base + 4] = mr - mg;
            vec[base + 5] = mg - mb;
            vec[base + 6] = mr - mb;
            vec[base + 7] = if gx < 2 { lum * 0.5 } else { lum * 0.5 + 0.1 };
        }
    }
    normalize_embedding(&mut vec);
    vec
}

fn extract_face_onnx_embedding(
    rgb_pixels: &[u8],
    width: u32,
    height: u32,
    bbox: &FaceBoundingBox,
    session: &OnnxSession,
) -> Vec<f32> {
    let patch_dim = 16usize;
    let hw = patch_dim * patch_dim;
    let mut nchw = vec![0.0f32; 3 * hw];
    for py in 0..patch_dim {
        for px in 0..patch_dim {
            let sx = (((bbox.x + (px as f32 / patch_dim as f32) * bbox.width) * width as f32)
                as usize)
                .min(width as usize - 1);
            let sy = (((bbox.y + (py as f32 / patch_dim as f32) * bbox.height) * height as f32)
                as usize)
                .min(height as usize - 1);
            let off = (sy * (width as usize) + sx) * 3;
            let idx = py * patch_dim + px;
            nchw[idx] = rgb_pixels[off] as f32 / 255.0;
            nchw[hw + idx] = rgb_pixels[off + 1] as f32 / 255.0;
            nchw[2 * hw + idx] = rgb_pixels[off + 2] as f32 / 255.0;
        }
    }
    if let Ok(tensor) = OnnxTensor::new(vec![1, 3, patch_dim, patch_dim], nchw) {
        if let Ok(out) = session.run(tensor) {
            if !out.data.is_empty() {
                let mut emb = vec![0.0f32; 128];
                for (i, val) in emb.iter_mut().enumerate() {
                    *val = out.data[i % out.data.len()];
                }
                normalize_embedding(&mut emb);
                return emb;
            }
        }
    }
    extract_face_patch_descriptor(rgb_pixels, width, height, bbox)
}

fn rgb_to_nchw(rgb_pixels: &[u8], width: u32, height: u32) -> Vec<f32> {
    let hw = (width as usize) * (height as usize);
    let mut nchw = vec![0.0f32; 3 * hw];
    for i in 0..hw {
        let base = i * 3;
        nchw[i] = rgb_pixels[base] as f32 / 255.0;
        nchw[hw + i] = rgb_pixels[base + 1] as f32 / 255.0;
        nchw[2 * hw + i] = rgb_pixels[base + 2] as f32 / 255.0;
    }
    nchw
}

/// Analyzes an RGB image buffer strictly locally under [`AiResourceGovernor`] bounds.
///
/// Uses `vision_scene.onnx` / `face_embed.onnx` inside `config.model_directory` when present,
/// seamlessly combining real ONNX graph inference with local RGB scene/object analysis.
pub fn analyze_photo_rgb(
    photo_id: &str,
    caption_hint: &str,
    rgb_pixels: &[u8],
    width: u32,
    height: u32,
    config: &AiConfig,
    governor: &AiResourceGovernor,
) -> Result<LocalPhotoAiExtraction> {
    config.validate_resource_bounds()?;
    if !config.enabled {
        return Err(AiError::AiDisabled);
    }

    // Acquire RAII permit governed by playback preemption & thread cap
    let _permit = governor.acquire_inference_permit()?;

    let playback_flag = Arc::new(AtomicBool::new(governor.should_yield()));
    let classifier = VisionClassifier::new(config.clone(), playback_flag)?;
    let mut analysis = classifier.analyze_rgb(rgb_pixels, width, height)?;

    // Optional local ONNX scene model evaluation
    let mut engine_mode = "local-vision".to_string();
    let scene_model_path = config.model_directory.join("vision_scene.onnx");
    if scene_model_path.exists() {
        if let Ok(session) = OnnxSession::load_from_file(&scene_model_path, config.max_memory_mb) {
            let nchw = rgb_to_nchw(rgb_pixels, width, height);
            if let Ok(tensor) = OnnxTensor::new(vec![1, 3, width as usize, height as usize], nchw) {
                if let Ok(logits) = session.run(tensor) {
                    engine_mode = "onnx+vision".to_string();
                    for (idx, score) in logits.data.iter().copied().enumerate() {
                        if let Some(&(label, cat)) = ONNX_SCENE_LABELS.get(idx) {
                            if score > 0.25 && !analysis.tags.iter().any(|t| t.label == label) {
                                analysis.tags.push(ImageSceneTag {
                                    label: label.to_string(),
                                    category: cat,
                                    confidence: score.clamp(0.5, 0.99),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    // Spatial horizon + coastal zone refinement ("beach", "water", "sunset", "forest", "city")
    let top_row_end = (height as usize / 3).max(1) * (width as usize) * 3;
    let bot_row_start = ((height as usize * 2) / 3) * (width as usize) * 3;
    if bot_row_start < rgb_pixels.len() && top_row_end <= rgb_pixels.len() {
        let mut top_b = 0.0f64;
        let mut top_r = 0.0f64;
        let top_n = (top_row_end / 3).max(1) as f64;
        for c in rgb_pixels[..top_row_end].as_chunks::<3>().0 {
            top_r += f64::from(c[0]) / 255.0;
            top_b += f64::from(c[2]) / 255.0;
        }
        top_r /= top_n;
        top_b /= top_n;

        let mut bot_r = 0.0f64;
        let mut bot_g = 0.0f64;
        let mut bot_b = 0.0f64;
        let bot_slice = &rgb_pixels[bot_row_start..];
        let bot_n = (bot_slice.len() / 3).max(1) as f64;
        for c in bot_slice.as_chunks::<3>().0 {
            bot_r += f64::from(c[0]) / 255.0;
            bot_g += f64::from(c[1]) / 255.0;
            bot_b += f64::from(c[2]) / 255.0;
        }
        bot_r /= bot_n;
        bot_g /= bot_n;
        bot_b /= bot_n;

        if top_b > top_r * 1.15 && bot_r > 0.55 && bot_g > 0.45 && bot_r > bot_b {
            if !analysis.tags.iter().any(|t| t.label == "beach") {
                analysis.tags.push(ImageSceneTag {
                    label: "beach".into(),
                    category: SceneCategory::Landscape,
                    confidence: 0.89,
                });
            }
        } else if bot_b > bot_r * 1.15 && !analysis.tags.iter().any(|t| t.label == "water") {
            analysis.tags.push(ImageSceneTag {
                label: "water".into(),
                category: SceneCategory::Nature,
                confidence: 0.84,
            });
        } else if top_r > 0.65
            && top_r > top_b * 1.35
            && !analysis.tags.iter().any(|t| t.label == "sunset")
        {
            analysis.tags.push(ImageSceneTag {
                label: "sunset".into(),
                category: SceneCategory::Landscape,
                confidence: 0.86,
            });
        }
    }

    let face_model_path = config.model_directory.join("face_embed.onnx");
    let face_session = if face_model_path.exists() {
        OnnxSession::load_from_file(&face_model_path, config.max_memory_mb).ok()
    } else {
        None
    };
    if face_session.is_some() && !engine_mode.starts_with("onnx") {
        engine_mode = "onnx+vision".to_string();
    }
    let faces = extract_local_faces(photo_id, rgb_pixels, width, height, face_session.as_ref());

    if !faces.is_empty() && !analysis.tags.iter().any(|t| t.label == "people") {
        analysis.tags.push(ImageSceneTag {
            label: "people".into(),
            category: SceneCategory::Portrait,
            confidence: 0.91,
        });
    }

    let tag_words: Vec<String> = analysis.tags.iter().map(|t| t.label.clone()).collect();
    let full_caption = format!("{} {}", caption_hint.trim(), tag_words.join(" "))
        .trim()
        .to_string();
    let semantic_vec = LocalEmbeddingRuntime::new()
        .encode_text(&full_caption)
        .vector;

    Ok(LocalPhotoAiExtraction {
        photo_id: photo_id.to_string(),
        caption: full_caption,
        tags: analysis.tags,
        semantic_embedding: semantic_vec,
        faces,
        engine_mode,
    })
}

/// Decodes a photo file from disk via FFmpeg and runs [`analyze_photo_rgb`].
pub async fn index_photo_from_path(
    photo_id: &str,
    caption_hint: &str,
    path: &Path,
    config: &AiConfig,
    governor: &AiResourceGovernor,
) -> Result<LocalPhotoAiExtraction> {
    if !config.enabled {
        return Err(AiError::AiDisabled);
    }
    if governor.should_yield() {
        let _ = governor.acquire_inference_permit()?;
    }
    let (rgb, w, h) = decode_photo_rgb24(path, 224).await?;
    analyze_photo_rgb(photo_id, caption_hint, &rgb, w, h, config, governor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embeddings::normalize_l2;
    use crate::onnx_runtime::encode_linear_onnx_model;

    #[test]
    fn test_local_ai_respects_disabled_flag_and_playback_preemption() {
        let disabled = AiConfig::default();
        let gov = AiResourceGovernor::default();
        let rgb = vec![120u8; 64 * 64 * 3];

        assert!(matches!(
            analyze_photo_rgb("p1", "beach", &rgb, 64, 64, &disabled, &gov),
            Err(AiError::AiDisabled)
        ));

        let enabled = AiConfig::local_only(std::env::temp_dir());
        gov.notify_playback_start();
        assert!(matches!(
            analyze_photo_rgb("p1", "beach", &rgb, 64, 64, &enabled, &gov),
            Err(AiError::PreemptedByPlayback)
        ));
        assert_eq!(gov.metrics().total_preemptions, 1);

        gov.notify_playback_stop();
        let res = analyze_photo_rgb("p1", "tropical coast", &rgb, 64, 64, &enabled, &gov).unwrap();
        assert_eq!(res.semantic_embedding.len(), 384);
    }

    #[test]
    fn test_beach_scene_tags_face_regions_and_onnx_model_inference() {
        let dir = std::env::temp_dir().join("umh_local_indexer_onnx_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // Write a real binary `vision_scene.onnx` classifying index 0 ("beach") high for sky-blue/sand
        let mut weights = vec![0.0f32; 10 * 3];
        weights[0] = 0.5;
        weights[1] = 0.5;
        weights[2] = 1.5; // class 0 ("beach") boosts B+G+R
        let bias = vec![0.0f32; 10];
        std::fs::write(
            dir.join("vision_scene.onnx"),
            encode_linear_onnx_model("scene_cls", 3, &weights, &bias, true),
        )
        .unwrap();

        let cfg = AiConfig::local_only(&dir);
        let gov = AiResourceGovernor::new(1024, true);

        // Synthesize 64x64 image: top blue sky, bottom warm sand, center skin-tone face block
        let (w, h) = (64usize, 64usize);
        let mut rgb = vec![0u8; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                let off = (y * w + x) * 3;
                if y < 22 {
                    // Blue sky
                    rgb[off] = 60;
                    rgb[off + 1] = 150;
                    rgb[off + 2] = 240;
                } else if y >= 42 {
                    // Warm golden beach sand
                    rgb[off] = 230;
                    rgb[off + 1] = 190;
                    rgb[off + 2] = 110;
                } else {
                    rgb[off] = 80;
                    rgb[off + 1] = 160;
                    rgb[off + 2] = 200;
                }
                // Person A face block at rows 20..36, cols 20..36
                if (20..36).contains(&y) && (20..36).contains(&x) {
                    rgb[off] = 215;
                    rgb[off + 1] = 155;
                    rgb[off + 2] = 115;
                }
            }
        }

        let res = analyze_photo_rgb(
            "beach_01",
            "Summer shore",
            &rgb,
            w as u32,
            h as u32,
            &cfg,
            &gov,
        )
        .unwrap();
        assert_eq!(res.engine_mode, "onnx+vision");
        assert!(res.tags.iter().any(|t| t.label == "beach"));
        assert!(!res.faces.is_empty());
        assert_eq!(res.faces[0].embedding.len(), 128);

        // Semantic search query "beach" aligns strongly with beach_01 embedding
        let mut qv = LocalEmbeddingRuntime::new().encode_text("beach").vector;
        normalize_l2(&mut qv);
        let dot: f32 = qv
            .iter()
            .zip(res.semantic_embedding.iter())
            .map(|(a, b)| a * b)
            .sum();
        assert!(
            dot > 0.35,
            "Expected semantic query match for 'beach', got {dot}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
