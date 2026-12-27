use std::cell::RefCell;

thread_local! {
    static RESULT_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn set_result(bytes: Vec<u8>) {
    RESULT_BUF.with(|buf| {
        *buf.borrow_mut() = bytes;
    });
}

#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// # Safety
/// `ptr` must have been allocated by `alloc(len)`.
#[no_mangle]
pub unsafe extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    if !ptr.is_null() && len > 0 {
        drop(Vec::from_raw_parts(ptr, 0, len));
    }
}

#[no_mangle]
pub extern "C" fn result_ptr() -> *const u8 {
    RESULT_BUF.with(|buf| buf.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn result_len() -> usize {
    RESULT_BUF.with(|buf| buf.borrow().len())
}

/// Returns 0 on success (AnalysisReport JSON stored in result buffer), 1 on error.
/// # Safety
/// `ptr` must point to `len` valid UTF-8 bytes.
#[no_mangle]
pub unsafe extern "C" fn analyze_trace(ptr: *const u8, len: usize) -> u32 {
    let slice = std::slice::from_raw_parts(ptr, len);
    let Ok(input) = std::str::from_utf8(slice) else {
        set_result(b"invalid UTF-8 input".to_vec());
        return 1;
    };
    match thinkxray_core::analyze_str(input) {
        Ok(rep) => {
            set_result(rep.to_json().into_bytes());
            0
        }
        Err(e) => {
            set_result(e.into_bytes());
            1
        }
    }
}

/// Returns 0 on success (DiffReport JSON stored in result buffer), 1 on error.
/// # Safety
/// `ptr_a`/`len_a` and `ptr_b`/`len_b` must point to valid UTF-8 bytes.
#[no_mangle]
pub unsafe extern "C" fn diff_traces(
    ptr_a: *const u8,
    len_a: usize,
    ptr_b: *const u8,
    len_b: usize,
) -> u32 {
    let slice_a = std::slice::from_raw_parts(ptr_a, len_a);
    let slice_b = std::slice::from_raw_parts(ptr_b, len_b);
    let (Ok(a), Ok(b)) = (std::str::from_utf8(slice_a), std::str::from_utf8(slice_b)) else {
        set_result(b"invalid UTF-8 input".to_vec());
        return 1;
    };
    match thinkxray_core::diff_traces(a, b, 5.0) {
        Ok(rep) => {
            set_result(rep.to_json().into_bytes());
            0
        }
        Err(e) => {
            set_result(e.into_bytes());
            1
        }
    }
}

/// Returns 0 on success (SVG bytes stored in result buffer), 1 on error.
/// # Safety
/// `ptr` must point to `len` valid UTF-8 bytes.
#[no_mangle]
pub unsafe extern "C" fn render_timeline(ptr: *const u8, len: usize, width: u32) -> u32 {
    let slice = std::slice::from_raw_parts(ptr, len);
    let Ok(input) = std::str::from_utf8(slice) else {
        set_result(b"invalid UTF-8 input".to_vec());
        return 1;
    };
    match thinkxray_core::analyze_str(input) {
        Ok(rep) => {
            let svg = thinkxray_core::render_timeline_svg(&rep, width);
            set_result(svg.into_bytes());
            0
        }
        Err(e) => {
            set_result(e.into_bytes());
            1
        }
    }
}

/// Scans a JSON array of `[{"name":"...","content":"..."}]` or a single session transcript in browser memory.
/// Returns 0 on success (ScanReport JSON stored in result buffer), 1 on error.
/// # Safety
/// `ptr` must point to `len` valid UTF-8 bytes.
#[no_mangle]
pub unsafe extern "C" fn scan_session_bundle(ptr: *const u8, len: usize) -> u32 {
    let slice = std::slice::from_raw_parts(ptr, len);
    let Ok(input) = std::str::from_utf8(slice) else {
        set_result(b"invalid UTF-8 input".to_vec());
        return 1;
    };
    match thinkxray_core::scan_bundle_json(input, thinkxray_core::AgentFilter::All, 20) {
        Ok(rep) => {
            set_result(rep.to_json().into_bytes());
            0
        }
        Err(e) => {
            set_result(e.into_bytes());
            1
        }
    }
}

/// Renders a strict-CSP SVG dashboard for a JSON bundle or single session transcript in browser memory.
/// Returns 0 on success (SVG bytes stored in result buffer), 1 on error.
/// # Safety
/// `ptr` must point to `len` valid UTF-8 bytes.
#[no_mangle]
pub unsafe extern "C" fn render_scan_card(ptr: *const u8, len: usize, width: u32) -> u32 {
    let slice = std::slice::from_raw_parts(ptr, len);
    let Ok(input) = std::str::from_utf8(slice) else {
        set_result(b"invalid UTF-8 input".to_vec());
        return 1;
    };
    match thinkxray_core::scan_bundle_json(input, thinkxray_core::AgentFilter::All, 20) {
        Ok(rep) => {
            let svg = thinkxray_core::render_scan_svg(&rep, width);
            set_result(svg.into_bytes());
            0
        }
        Err(e) => {
            set_result(e.into_bytes());
            1
        }
    }
}

/// Reconstructs per-turn tool calls, duplicate reads, reasoning steps, and cache drops for a single session.
/// Returns 0 on success (JSON stored in result buffer), 1 on error.
/// # Safety
/// `ptr` must point to `len` valid UTF-8 bytes.
#[no_mangle]
pub unsafe extern "C" fn inspect_session_detail(ptr: *const u8, len: usize) -> u32 {
    let slice = std::slice::from_raw_parts(ptr, len);
    let Ok(input) = std::str::from_utf8(slice) else {
        set_result(b"invalid UTF-8 input".to_vec());
        return 1;
    };
    match thinkxray_core::inspect_session_detail_from_str("session.jsonl", input) {
        Some(json) => {
            set_result(json.into_bytes());
            0
        }
        None => {
            set_result(b"could not parse coding-agent session transcript".to_vec());
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wasm_abi_roundtrip_works() {
        let sample = "<think>First check 17 * 24 = 408.\n\nWait, let me double-check 17 * 24.\n\nWait, let me double-check 17 * 24.\n\nWait, let me double-check 17 * 24.\n\nTherefore 408.</think>\n408";
        let ptr = alloc(sample.len());
        unsafe {
            std::ptr::copy_nonoverlapping(sample.as_ptr(), ptr, sample.len());
            let rc = analyze_trace(ptr, sample.len());
            assert_eq!(rc, 0);
            let out_slice = std::slice::from_raw_parts(result_ptr(), result_len());
            let json_out = std::str::from_utf8(out_slice).unwrap();
            assert!(json_out.contains("\"loop_detected\":true"));
            assert!(json_out.contains("overthinking_tax_pct"));

            let rc_svg = render_timeline(ptr, sample.len(), 1100);
            assert_eq!(rc_svg, 0);
            let svg_slice = std::slice::from_raw_parts(result_ptr(), result_len());
            let svg_out = std::str::from_utf8(svg_slice).unwrap();
            assert!(svg_out.starts_with("<svg "));

            let rc_diff = diff_traces(ptr, sample.len(), ptr, sample.len());
            dealloc(ptr, sample.len());
            assert_eq!(rc_diff, 0);
            let diff_slice = std::slice::from_raw_parts(result_ptr(), result_len());
            let diff_out = std::str::from_utf8(diff_slice).unwrap();
            assert!(diff_out.contains("\"token_delta\":0"));
        }
    }

    #[test]
    fn wasm_scan_bundle_and_card_work() {
        let single = r#"{"type":"assistant","sessionId":"s1","message":{"id":"m1","model":"claude-sonnet-4-5","role":"assistant","usage":{"input_tokens":1000,"output_tokens":200,"cache_read_input_tokens":5000},"content":[{"type":"tool_use","id":"u1","name":"Read","input":{"file_path":"src/lib.rs"}},{"type":"tool_use","id":"u2","name":"Read","input":{"file_path":"src/lib.rs"}}]}}"#;
        let bundle = format!(
            r#"[{{"name":".claude/projects/demo/s1.jsonl","content":"{}"}}]"#,
            single.replace('"', "\\\"")
        );
        let ptr = alloc(bundle.len());
        unsafe {
            std::ptr::copy_nonoverlapping(bundle.as_ptr(), ptr, bundle.len());
            let rc = scan_session_bundle(ptr, bundle.len());
            assert_eq!(rc, 0);
            let json_out =
                std::str::from_utf8(std::slice::from_raw_parts(result_ptr(), result_len()))
                    .unwrap();
            assert!(json_out.contains("\"sessions_scanned\":1"));
            assert!(json_out.contains("\"duplicate_reads\":1"));

            let rc_svg = render_scan_card(ptr, bundle.len(), 1140);
            dealloc(ptr, bundle.len());
            assert_eq!(rc_svg, 0);
            let svg_out =
                std::str::from_utf8(std::slice::from_raw_parts(result_ptr(), result_len()))
                    .unwrap();
            assert!(svg_out.starts_with("<svg "));
            assert!(!svg_out.contains("<style"));
        }

        let s_ptr = alloc(single.len());
        unsafe {
            std::ptr::copy_nonoverlapping(single.as_ptr(), s_ptr, single.len());
            let rc_det = inspect_session_detail(s_ptr, single.len());
            dealloc(s_ptr, single.len());
            assert_eq!(rc_det, 0);
            let det_out =
                std::str::from_utf8(std::slice::from_raw_parts(result_ptr(), result_len()))
                    .unwrap();
            assert!(det_out.contains("\"tool_events\":["));
            assert!(det_out.contains("\"is_duplicate\":true"));
        }
    }
}
