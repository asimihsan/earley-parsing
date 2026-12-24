// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Deterministic workload for profiling bounded recognition and traversal.

#![allow(clippy::expect_used, clippy::panic)]

#[path = "util/resumable_workload.rs"]
mod resumable_workload;

use resumable_workload::{SIZES, Workload};
use sha2::{Digest, Sha256};
use std::fmt::Write;
use std::hint::black_box;

fn main() {
    let mut args = std::env::args().skip(1);
    let symbols: usize = args.next().expect("symbol count").parse().expect("integer");
    let repetitions: usize = args.next().expect("repetitions").parse().expect("integer");
    let canonical_json = match args.next().as_deref() {
        None => false,
        Some("--canonical-json") => true,
        Some(argument) => panic!("unsupported argument: {argument}"),
    };
    assert!(args.next().is_none());
    assert!(SIZES.contains(&symbols), "supported sizes are 48 and 192");
    assert!((1..=20_000).contains(&repetitions));

    let workload = Workload::new(symbols);
    for _ in 1..repetitions {
        black_box(workload.run());
    }
    let (recognition_steps, cst) = black_box(workload.run());
    workload.check(&cst);
    let events_digest = hexadecimal(&Sha256::digest(format!("{:?}", cst.events())));
    let source_digest = hexadecimal(&workload.source.digest());
    if canonical_json {
        // Match the earlier calibration's sorted compact JSON encoding.
        print!(
            concat!(
                "{{\"events_sha256\":\"{}\",\"forest_nodes\":{},\"packed_edges\":{},",
                "\"recognition_steps\":{},\"repetitions\":{},\"source_sha256\":\"{}\",",
                "\"symbols\":{},\"traversal_steps\":{},\"workload\":\"resumable-long-rhs-v1\"}}"
            ),
            events_digest,
            cst.forest_nodes(),
            cst.packed_edges(),
            recognition_steps,
            repetitions,
            source_digest,
            symbols,
            cst.transitions(),
        );
        return;
    }
    println!(
        concat!(
            "{{\"workload\":\"resumable-long-rhs-v1\",\"symbols\":{},\"repetitions\":{},",
            "\"source_sha256\":\"{}\",\"events_sha256\":\"{}\",",
            "\"recognition_steps\":{},\"traversal_steps\":{},\"forest_nodes\":{},\"packed_edges\":{}}}"
        ),
        symbols,
        repetitions,
        source_digest,
        events_digest,
        recognition_steps,
        cst.transitions(),
        cst.forest_nodes(),
        cst.packed_edges(),
    );
}

fn hexadecimal(bytes: &[u8]) -> String {
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(result, "{byte:02x}").expect("writing to a String cannot fail");
    }
    result
}
