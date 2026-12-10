//! Pure-Rust zero-dependency ONNX v3 binary model loader and tensor executor (`Subphase 4.2.1`).
//!
//! Parses standard `.onnx` Protobuf (`ModelProto` / `GraphProto` / `NodeProto` / `TensorProto`)
//! files strictly from local disk without external network calls or unsafe native bindings.

#![forbid(unsafe_code)]

use crate::error::{AiError, Result};
use std::collections::HashMap;
use std::path::Path;

/// Dense row-major `f32` tensor used by local ONNX graphs.
#[derive(Debug, Clone, PartialEq)]
pub struct OnnxTensor {
    /// Tensor dimensions (e.g., `[1, 3, 224, 224]` or `[1, 128]`).
    pub dims: Vec<usize>,
    /// Row-major `f32` elements.
    pub data: Vec<f32>,
}

impl OnnxTensor {
    /// Creates a new tensor verifying shape product equals element count.
    pub fn new(dims: Vec<usize>, data: Vec<f32>) -> Result<Self> {
        let expected: usize = dims.iter().copied().product::<usize>().max(1);
        if !dims.is_empty() && data.len() != expected {
            return Err(AiError::InvalidModelInput(format!(
                "ONNX tensor shape {dims:?} requires {expected} elements, got {}",
                data.len()
            )));
        }
        Ok(Self { dims, data })
    }
}

#[derive(Debug, Clone, Default)]
struct OnnxNode {
    op_type: String,
    inputs: Vec<String>,
    outputs: Vec<String>,
    ints_attrs: HashMap<String, Vec<i64>>,
    int_attrs: HashMap<String, i64>,
}

/// Parsed local ONNX computation graph ready for repeated CPU inference.
#[derive(Debug, Clone)]
pub struct OnnxSession {
    graph_name: String,
    input_name: String,
    output_name: String,
    initializers: HashMap<String, OnnxTensor>,
    nodes: Vec<OnnxNode>,
}

fn read_varint(buf: &[u8], pos: &mut usize) -> Result<u64> {
    let mut val = 0u64;
    let mut shift = 0u32;
    while *pos < buf.len() && shift < 64 {
        let b = buf[*pos];
        *pos += 1;
        val |= u64::from(b & 0x7F) << shift;
        if (b & 0x80) == 0 {
            return Ok(val);
        }
        shift += 7;
    }
    Err(AiError::InvalidModelInput(
        "Truncated protobuf varint".into(),
    ))
}

fn read_bytes<'a>(buf: &'a [u8], pos: &mut usize) -> Result<&'a [u8]> {
    let len = read_varint(buf, pos)? as usize;
    if *pos + len > buf.len() {
        return Err(AiError::InvalidModelInput(
            "Truncated protobuf length-delimited field".into(),
        ));
    }
    let slice = &buf[*pos..*pos + len];
    *pos += len;
    Ok(slice)
}

fn skip_field(buf: &[u8], pos: &mut usize, wire_type: u64) -> Result<()> {
    match wire_type {
        0 => {
            let _ = read_varint(buf, pos)?;
        }
        1 => {
            if *pos + 8 > buf.len() {
                return Err(AiError::InvalidModelInput("Truncated 64-bit field".into()));
            }
            *pos += 8;
        }
        2 => {
            let _ = read_bytes(buf, pos)?;
        }
        5 => {
            if *pos + 4 > buf.len() {
                return Err(AiError::InvalidModelInput("Truncated 32-bit field".into()));
            }
            *pos += 4;
        }
        _ => {
            return Err(AiError::InvalidModelInput(format!(
                "Unsupported protobuf wire type {wire_type}"
            )));
        }
    }
    Ok(())
}

fn parse_packed_varints(slice: &[u8]) -> Result<Vec<i64>> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < slice.len() {
        out.push(read_varint(slice, &mut pos)? as i64);
    }
    Ok(out)
}

fn parse_tensor_proto(buf: &[u8]) -> Result<(String, OnnxTensor)> {
    let mut pos = 0usize;
    let mut dims: Vec<usize> = Vec::new();
    let mut float_data: Vec<f32> = Vec::new();
    let mut raw_data: Option<&[u8]> = None;
    let mut name = String::new();

    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        let field = tag >> 3;
        let wire = tag & 0x07;
        match (field, wire) {
            (1, 0) => dims.push(read_varint(buf, &mut pos)? as usize),
            (1, 2) => {
                let s = read_bytes(buf, &mut pos)?;
                for d in parse_packed_varints(s)? {
                    dims.push(d.max(0) as usize);
                }
            }
            (4, 5) => {
                if pos + 4 > buf.len() {
                    return Err(AiError::InvalidModelInput("Truncated float".into()));
                }
                let f = f32::from_le_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]);
                pos += 4;
                float_data.push(f);
            }
            (4, 2) => {
                let s = read_bytes(buf, &mut pos)?;
                for chunk in s.chunks_exact(4) {
                    float_data.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
                }
            }
            (8, 2) => {
                name = String::from_utf8_lossy(read_bytes(buf, &mut pos)?).into_owned();
            }
            (9, 2) => {
                raw_data = Some(read_bytes(buf, &mut pos)?);
            }
            _ => skip_field(buf, &mut pos, wire)?,
        }
    }

    if float_data.is_empty() {
        if let Some(raw) = raw_data {
            for chunk in raw.chunks_exact(4) {
                float_data.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
            }
        }
    }

    Ok((name, OnnxTensor::new(dims, float_data)?))
}

fn parse_attribute_proto(buf: &[u8]) -> Result<(String, Option<i64>, Option<Vec<i64>>)> {
    let mut pos = 0usize;
    let mut name = String::new();
    let mut single_int: Option<i64> = None;
    let mut ints: Vec<i64> = Vec::new();
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        match (tag >> 3, tag & 0x07) {
            (1, 2) => name = String::from_utf8_lossy(read_bytes(buf, &mut pos)?).into_owned(),
            (3, 0) => single_int = Some(read_varint(buf, &mut pos)? as i64),
            (7, 0) => ints.push(read_varint(buf, &mut pos)? as i64),
            (7, 2) => ints.extend(parse_packed_varints(read_bytes(buf, &mut pos)?)?),
            (_, w) => skip_field(buf, &mut pos, w)?,
        }
    }
    Ok((
        name,
        single_int,
        if ints.is_empty() { None } else { Some(ints) },
    ))
}

fn parse_node_proto(buf: &[u8]) -> Result<OnnxNode> {
    let mut pos = 0usize;
    let mut node = OnnxNode::default();
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        match (tag >> 3, tag & 0x07) {
            (1, 2) => node
                .inputs
                .push(String::from_utf8_lossy(read_bytes(buf, &mut pos)?).into_owned()),
            (2, 2) => node
                .outputs
                .push(String::from_utf8_lossy(read_bytes(buf, &mut pos)?).into_owned()),
            (4, 2) => {
                node.op_type = String::from_utf8_lossy(read_bytes(buf, &mut pos)?).into_owned()
            }
            (5, 2) => {
                let (aname, ival, ivec) = parse_attribute_proto(read_bytes(buf, &mut pos)?)?;
                if let Some(v) = ival {
                    node.int_attrs.insert(aname.clone(), v);
                }
                if let Some(vs) = ivec {
                    node.ints_attrs.insert(aname, vs);
                }
            }
            (_, w) => skip_field(buf, &mut pos, w)?,
        }
    }
    Ok(node)
}

fn parse_value_info_name(buf: &[u8]) -> Result<String> {
    let mut pos = 0usize;
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        match (tag >> 3, tag & 0x07) {
            (1, 2) => return Ok(String::from_utf8_lossy(read_bytes(buf, &mut pos)?).into_owned()),
            (_, w) => skip_field(buf, &mut pos, w)?,
        }
    }
    Ok(String::new())
}

impl OnnxSession {
    /// Parses a binary `.onnx` model file from disk while enforcing a strict RAM size budget.
    pub fn load_from_file(path: &Path, max_memory_mb: usize) -> Result<Self> {
        let meta = std::fs::metadata(path).map_err(|_| AiError::ModelNotFound {
            path: path.display().to_string(),
        })?;
        let max_bytes = (max_memory_mb.max(1) as u64) * 1024 * 1024;
        if meta.len() > max_bytes {
            return Err(AiError::ResourceLimitExceeded {
                resource: "ONNX Model File (MB)",
                current: (meta.len() / (1024 * 1024)) as usize,
                limit: max_memory_mb,
            });
        }
        let bytes = std::fs::read(path).map_err(|e| AiError::InferenceFailed {
            reason: format!("Cannot read ONNX model {}: {e}", path.display()),
        })?;
        Self::from_bytes(&bytes)
    }

    /// Parses an in-memory `.onnx` `ModelProto` byte stream.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let mut pos = 0usize;
        let mut graph_slice: Option<&[u8]> = None;
        while pos < bytes.len() {
            let tag = read_varint(bytes, &mut pos)?;
            match (tag >> 3, tag & 0x07) {
                (7, 2) => graph_slice = Some(read_bytes(bytes, &mut pos)?),
                (_, w) => skip_field(bytes, &mut pos, w)?,
            }
        }
        let g = graph_slice.ok_or_else(|| {
            AiError::InvalidModelInput("ONNX ModelProto missing GraphProto".into())
        })?;

        let mut gpos = 0usize;
        let mut graph_name = String::from("onnx_graph");
        let mut nodes = Vec::new();
        let mut initializers = HashMap::new();
        let mut inputs = Vec::new();
        let mut outputs = Vec::new();

        while gpos < g.len() {
            let tag = read_varint(g, &mut gpos)?;
            match (tag >> 3, tag & 0x07) {
                (1, 2) => nodes.push(parse_node_proto(read_bytes(g, &mut gpos)?)?),
                (2, 2) => {
                    graph_name = String::from_utf8_lossy(read_bytes(g, &mut gpos)?).into_owned()
                }
                (5, 2) => {
                    let (tname, tensor) = parse_tensor_proto(read_bytes(g, &mut gpos)?)?;
                    initializers.insert(tname, tensor);
                }
                (11, 2) => inputs.push(parse_value_info_name(read_bytes(g, &mut gpos)?)?),
                (12, 2) => outputs.push(parse_value_info_name(read_bytes(g, &mut gpos)?)?),
                (_, w) => skip_field(g, &mut gpos, w)?,
            }
        }

        let input_name = inputs
            .into_iter()
            .find(|n| !initializers.contains_key(n))
            .or_else(|| nodes.first().and_then(|n| n.inputs.first().cloned()))
            .unwrap_or_else(|| "input".to_string());
        let output_name = outputs
            .into_iter()
            .last()
            .or_else(|| nodes.last().and_then(|n| n.outputs.first().cloned()))
            .unwrap_or_else(|| "output".to_string());

        Ok(Self {
            graph_name,
            input_name,
            output_name,
            initializers,
            nodes,
        })
    }

    /// Graph identifier embedded in the loaded `.onnx` file.
    #[must_use]
    pub fn graph_name(&self) -> &str {
        &self.graph_name
    }

    /// Primary graph input tensor name.
    #[must_use]
    pub fn input_name(&self) -> &str {
        &self.input_name
    }

    /// Primary graph output tensor name.
    #[must_use]
    pub fn output_name(&self) -> &str {
        &self.output_name
    }

    /// Executes the parsed ONNX node sequence synchronously on `input`.
    pub fn run(&self, input: OnnxTensor) -> Result<OnnxTensor> {
        let mut env: HashMap<String, OnnxTensor> = self.initializers.clone();
        env.insert(self.input_name.clone(), input);

        for node in &self.nodes {
            let x = node
                .inputs
                .first()
                .and_then(|k| env.get(k))
                .ok_or_else(|| {
                    AiError::InvalidModelInput(format!(
                        "Missing input tensor for ONNX op '{}'",
                        node.op_type
                    ))
                })?;

            let out_tensor = match node.op_type.as_str() {
                "Relu" => OnnxTensor {
                    dims: x.dims.clone(),
                    data: x.data.iter().map(|v| v.max(0.0)).collect(),
                },
                "Sigmoid" => OnnxTensor {
                    dims: x.dims.clone(),
                    data: x.data.iter().map(|v| 1.0 / (1.0 + (-v).exp())).collect(),
                },
                "Tanh" => OnnxTensor {
                    dims: x.dims.clone(),
                    data: x.data.iter().map(|v| v.tanh()).collect(),
                },
                "Softmax" => {
                    let cols = *x.dims.last().unwrap_or(&x.data.len()).max(&1);
                    let mut out = x.data.clone();
                    for row in out.chunks_exact_mut(cols) {
                        let m = row.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                        let mut sum = 0.0f32;
                        for v in row.iter_mut() {
                            *v = (*v - m).exp();
                            sum += *v;
                        }
                        if sum > 0.0 {
                            for v in row.iter_mut() {
                                *v /= sum;
                            }
                        }
                    }
                    OnnxTensor {
                        dims: x.dims.clone(),
                        data: out,
                    }
                }
                "Flatten" => {
                    let axis = node.int_attrs.get("axis").copied().unwrap_or(1).max(0) as usize;
                    let outer: usize = x.dims.iter().take(axis).copied().product::<usize>().max(1);
                    let inner: usize = x.dims.iter().skip(axis).copied().product::<usize>().max(1);
                    OnnxTensor {
                        dims: vec![outer, inner],
                        data: x.data.clone(),
                    }
                }
                "GlobalAveragePool" if x.dims.len() == 4 => {
                    let (n, c, h, w) = (x.dims[0], x.dims[1], x.dims[2], x.dims[3]);
                    let hw = (h * w).max(1);
                    let mut out = Vec::with_capacity(n * c);
                    for ni in 0..n {
                        for ci in 0..c {
                            let base = (ni * c + ci) * hw;
                            let mean = x.data[base..base + hw].iter().sum::<f32>() / hw as f32;
                            out.push(mean);
                        }
                    }
                    OnnxTensor {
                        dims: vec![n, c, 1, 1],
                        data: out,
                    }
                }
                "Add" => {
                    let b = node.inputs.get(1).and_then(|k| env.get(k)).ok_or_else(|| {
                        AiError::InvalidModelInput("Add missing second input".into())
                    })?;
                    let mut out = x.data.clone();
                    if !b.data.is_empty() {
                        for (idx, val) in out.iter_mut().enumerate() {
                            *val += b.data[idx % b.data.len()];
                        }
                    }
                    OnnxTensor {
                        dims: x.dims.clone(),
                        data: out,
                    }
                }
                "MatMul" | "Gemm" => {
                    let w = node.inputs.get(1).and_then(|k| env.get(k)).ok_or_else(|| {
                        AiError::InvalidModelInput("Gemm/MatMul missing weight".into())
                    })?;
                    let trans_b = node.int_attrs.get("transB").copied().unwrap_or(0) != 0;
                    let m = *x.dims.first().unwrap_or(&1).max(&1);
                    let k = x.data.len() / m;
                    let n = if trans_b {
                        *w.dims.first().unwrap_or(&1).max(&1)
                    } else {
                        *w.dims.last().unwrap_or(&1).max(&1)
                    };
                    let mut out = vec![0.0f32; m * n];
                    for mi in 0..m {
                        for ni in 0..n {
                            let mut acc = 0.0f32;
                            for ki in 0..k {
                                let w_val = if trans_b {
                                    w.data[ni * k + ki]
                                } else {
                                    w.data[ki * n + ni]
                                };
                                acc += x.data[mi * k + ki] * w_val;
                            }
                            out[mi * n + ni] = acc;
                        }
                    }
                    if let Some(bias_name) = node.inputs.get(2) {
                        if let Some(bias) = env.get(bias_name) {
                            for mi in 0..m {
                                for ni in 0..n {
                                    if !bias.data.is_empty() {
                                        out[mi * n + ni] += bias.data[ni % bias.data.len()];
                                    }
                                }
                            }
                        }
                    }
                    OnnxTensor {
                        dims: vec![m, n],
                        data: out,
                    }
                }
                "Conv" if x.dims.len() == 4 => {
                    let w =
                        node.inputs.get(1).and_then(|k| env.get(k)).ok_or_else(|| {
                            AiError::InvalidModelInput("Conv missing kernel".into())
                        })?;
                    let (n, c_in, h, w_in) = (x.dims[0], x.dims[1], x.dims[2], x.dims[3]);
                    let (c_out, _, kh, kw) = (w.dims[0], w.dims[1], w.dims[2], w.dims[3]);
                    let strides = node
                        .ints_attrs
                        .get("strides")
                        .cloned()
                        .unwrap_or_else(|| vec![1, 1]);
                    let (sy, sx) = (
                        strides[0].max(1) as usize,
                        strides.get(1).copied().unwrap_or(1).max(1) as usize,
                    );
                    let oh = (h.saturating_sub(kh)) / sy + 1;
                    let ow = (w_in.saturating_sub(kw)) / sx + 1;
                    let mut out = vec![0.0f32; n * c_out * oh * ow];
                    let bias = node.inputs.get(2).and_then(|k| env.get(k));

                    for ni in 0..n {
                        for co in 0..c_out {
                            let b_val = bias.and_then(|b| b.data.get(co).copied()).unwrap_or(0.0);
                            for oy in 0..oh {
                                for ox in 0..ow {
                                    let mut sum = b_val;
                                    for ci in 0..c_in {
                                        for ky in 0..kh {
                                            for kx in 0..kw {
                                                let iy = oy * sy + ky;
                                                let ix = ox * sx + kx;
                                                let xv =
                                                    x.data[((ni * c_in + ci) * h + iy) * w_in + ix];
                                                let wv =
                                                    w.data[((co * c_in + ci) * kh + ky) * kw + kx];
                                                sum += xv * wv;
                                            }
                                        }
                                    }
                                    out[((ni * c_out + co) * oh + oy) * ow + ox] = sum;
                                }
                            }
                        }
                    }
                    OnnxTensor {
                        dims: vec![n, c_out, oh, ow],
                        data: out,
                    }
                }
                other => {
                    return Err(AiError::InvalidModelInput(format!(
                        "Unsupported ONNX operator '{other}'"
                    )));
                }
            };

            if let Some(out_name) = node.outputs.first() {
                env.insert(out_name.clone(), out_tensor);
            }
        }

        env.remove(&self.output_name).ok_or_else(|| {
            AiError::InvalidModelInput(format!(
                "ONNX execution finished without producing '{}'",
                self.output_name
            ))
        })
    }
}

/// Encodes a valid binary `.onnx` `ModelProto` (useful for synthesizing local quantized test models).
pub fn encode_linear_onnx_model(
    graph_name: &str,
    in_features: usize,
    weights_transposed: &[f32],
    bias: &[f32],
    use_global_pool: bool,
) -> Vec<u8> {
    fn push_varint(out: &mut Vec<u8>, mut v: u64) {
        while v >= 0x80 {
            out.push(((v as u8) & 0x7F) | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }
    fn push_bytes_field(out: &mut Vec<u8>, field_num: u64, payload: &[u8]) {
        push_varint(out, (field_num << 3) | 2);
        push_varint(out, payload.len() as u64);
        out.extend_from_slice(payload);
    }
    fn encode_tensor(name: &str, dims: &[usize], data: &[f32]) -> Vec<u8> {
        let mut t = Vec::new();
        for &d in dims {
            push_varint(&mut t, 1 << 3);
            push_varint(&mut t, d as u64);
        }
        push_varint(&mut t, 2 << 3);
        push_varint(&mut t, 1); // TensorProto.FLOAT
        let mut raw = Vec::with_capacity(data.len() * 4);
        for f in data {
            raw.extend_from_slice(&f.to_le_bytes());
        }
        push_bytes_field(&mut t, 8, name.as_bytes());
        push_bytes_field(&mut t, 9, &raw);
        t
    }
    fn encode_node(op: &str, inputs: &[&str], outputs: &[&str], trans_b: Option<i64>) -> Vec<u8> {
        let mut n = Vec::new();
        for i in inputs {
            push_bytes_field(&mut n, 1, i.as_bytes());
        }
        for o in outputs {
            push_bytes_field(&mut n, 2, o.as_bytes());
        }
        push_bytes_field(&mut n, 4, op.as_bytes());
        if let Some(tb) = trans_b {
            let mut attr = Vec::new();
            push_bytes_field(&mut attr, 1, b"transB");
            push_varint(&mut attr, 3 << 3);
            push_varint(&mut attr, tb as u64);
            push_varint(&mut attr, 20 << 3);
            push_varint(&mut attr, 2); // INT
            push_bytes_field(&mut n, 5, &attr);
        }
        n
    }
    fn encode_vi(name: &str) -> Vec<u8> {
        let mut vi = Vec::new();
        push_bytes_field(&mut vi, 1, name.as_bytes());
        vi
    }

    let out_features = bias.len().max(1);
    let mut graph = Vec::new();

    if use_global_pool {
        push_bytes_field(
            &mut graph,
            1,
            &encode_node("GlobalAveragePool", &["input"], &["pooled"], None),
        );
        push_bytes_field(
            &mut graph,
            1,
            &encode_node("Flatten", &["pooled"], &["flat"], None),
        );
        push_bytes_field(
            &mut graph,
            1,
            &encode_node("Gemm", &["flat", "W", "B"], &["output"], Some(1)),
        );
    } else {
        push_bytes_field(
            &mut graph,
            1,
            &encode_node("Gemm", &["input", "W", "B"], &["output"], Some(1)),
        );
    }

    push_bytes_field(&mut graph, 2, graph_name.as_bytes());
    push_bytes_field(
        &mut graph,
        5,
        &encode_tensor("W", &[out_features, in_features], weights_transposed),
    );
    push_bytes_field(&mut graph, 5, &encode_tensor("B", &[out_features], bias));
    push_bytes_field(&mut graph, 11, &encode_vi("input"));
    push_bytes_field(&mut graph, 12, &encode_vi("output"));

    let mut model = Vec::new();
    push_varint(&mut model, 1 << 3);
    push_varint(&mut model, 9); // ir_version
    push_bytes_field(&mut model, 7, &graph);
    model
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_and_execute_real_binary_onnx_model() {
        // Build a real 4D-input -> GlobalAveragePool -> Flatten -> Gemm(transB=1) model
        // Class 0 favors Red channel ([2.0, -1.0, -1.0]); Class 1 favors Blue channel ([-1.0, -1.0, 2.0])
        let weights = vec![2.0, -1.0, -1.0, -1.0, -1.0, 2.0];
        let bias = vec![0.0, 0.0];
        let onnx_bytes = encode_linear_onnx_model("umh_scene_test", 3, &weights, &bias, true);

        let dir = std::env::temp_dir().join("umh_onnx_runtime_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let model_path = dir.join("vision_scene.onnx");
        std::fs::write(&model_path, &onnx_bytes).unwrap();

        let session = OnnxSession::load_from_file(&model_path, 64).unwrap();
        assert_eq!(session.graph_name(), "umh_scene_test");

        // Feed a pure-Blue 1x3x4x4 NCHW input -> Class 1 logit must dominate Class 0
        let hw = 16;
        let mut blue_nchw = vec![0.0f32; 3 * hw];
        for px in blue_nchw.iter_mut().take(3 * hw).skip(2 * hw) {
            *px = 1.0;
        }
        let output = session
            .run(OnnxTensor::new(vec![1, 3, 4, 4], blue_nchw).unwrap())
            .unwrap();
        assert_eq!(output.dims, vec![1, 2]);
        assert!(output.data[1] > output.data[0]);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
