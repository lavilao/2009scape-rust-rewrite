//! Compare offline RT4 gameplay streams or ordered bidirectional traces.
use rs2009_protocol::rt4::{read_frame, sizes::*};
use std::{env, fs, io::Read, path::Path, process::ExitCode};

const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_FRAMES: usize = 250_000;
const USAGE: &str = "usage: rt4_diff from-client|from-server|trace REFERENCE CANDIDATE";

fn load(path: &Path) -> Result<Vec<u8>, String> {
    let metadata = fs::metadata(path).map_err(|e| e.to_string())?;
    if !metadata.is_file() {
        return Err("expected a regular file".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() > MAX_BYTES {
        return Err(format!("input exceeds {MAX_BYTES} bytes"));
    }
    Ok(bytes)
}

async fn compare_frame(
    reference: &mut &[u8],
    candidate: &mut &[u8],
    sizes: &[i16; 256],
    offset: usize,
    position: impl Fn() -> String,
) -> Result<(), String> {
    let total = offset + reference.len();
    let opcode = match (reference.first(), candidate.first()) {
        (None, _) => return Err(format!("{}: extra candidate frame", position())),
        (_, None) => return Err(format!("{}: missing candidate frame", position())),
        (Some(a), Some(b)) if a != b => {
            return Err(format!("{}: expected opcode {a}, got {b}", position()))
        }
        (Some(&op), _) => op,
    };
    let (_, expected) = read_frame(reference, sizes)
        .await
        .map_err(|e| format!("{}: reference opcode {opcode}: {e}", position()))?;
    let (_, actual) = read_frame(candidate, sizes)
        .await
        .map_err(|e| format!("{}: candidate opcode {opcode}: {e}", position()))?;
    if expected.len() != actual.len() {
        return Err(format!(
            "{}: opcode {opcode} expected length {}, got {}",
            position(),
            expected.len(),
            actual.len()
        ));
    }
    if let Some(i) = expected.iter().zip(&actual).position(|(a, b)| a != b) {
        let byte = total - reference.len() - expected.len() + i;
        return Err(format!(
            "{}: opcode {opcode} differs at body offset {i} (stream offset {byte})",
            position()
        ));
    }
    Ok(())
}

async fn compare(
    mut reference: &[u8],
    mut candidate: &[u8],
    sizes: &[i16; 256],
) -> Result<usize, String> {
    let total = reference.len();
    let mut count = 0;
    while !reference.is_empty() || !candidate.is_empty() {
        if count == MAX_FRAMES {
            return Err(format!("input exceeds {MAX_FRAMES} frames"));
        }
        count += 1;
        // All earlier frames matched, so their wire lengths were identical.
        let offset = total - reference.len();
        let position = || format!("frame {count} at stream offset {offset}");
        compare_frame(&mut reference, &mut candidate, sizes, offset, position).await?;
    }
    if count == 0 {
        return Err("both streams are empty".into());
    }
    Ok(count)
}

fn trace_line(line: &[u8]) -> Result<(&'static str, Vec<u8>), &'static str> {
    let line = line
        .strip_suffix(b"\r\n")
        .or_else(|| line.strip_suffix(b"\n"))
        .unwrap_or(line);
    let (direction, bytes) = match line {
        [b'C', b' ', rest @ ..] => ("from-client", rest),
        [b'S', b' ', rest @ ..] => ("from-server", rest),
        _ => return Err("expected C or S followed by a space and a hex frame"),
    };
    // One opcode, up to two length bytes and a u16-sized body.
    if bytes.is_empty() || bytes.len() > 2 * (3 + u16::MAX as usize) {
        return Err("empty or oversized frame");
    }
    let frame = hex::decode(bytes).map_err(|_| "invalid hex frame")?;
    Ok((direction, frame))
}

async fn compare_trace(reference: &[u8], candidate: &[u8]) -> Result<(usize, usize), String> {
    let mut left = reference.split_inclusive(|&b| b == b'\n');
    let mut right = candidate.split_inclusive(|&b| b == b'\n');
    let mut count = 0;
    let mut offset = 0;
    loop {
        let (a, b) = match (left.next(), right.next()) {
            (None, None) => break,
            (None, _) => return Err(format!("line {}: extra candidate frame", count + 1)),
            (_, None) => return Err(format!("line {}: missing candidate frame", count + 1)),
            (Some(a), Some(b)) => (a, b),
        };
        if count == MAX_FRAMES {
            return Err(format!("input exceeds {MAX_FRAMES} frames"));
        }
        count += 1;
        let (expected, reference) =
            trace_line(a).map_err(|e| format!("line {count}: reference: {e}"))?;
        let (actual, candidate) =
            trace_line(b).map_err(|e| format!("line {count}: candidate: {e}"))?;
        if expected != actual {
            return Err(format!("line {count}: expected {expected}, got {actual}"));
        }
        let sizes = if expected == "from-client" {
            &FROM_CLIENT
        } else {
            &FROM_SERVER
        };
        let (mut a, mut b) = (reference.as_slice(), candidate.as_slice());
        let position = || format!("line {count} ({expected}) at stream offset {offset}");
        compare_frame(&mut a, &mut b, sizes, offset, position).await?;
        for (side, remaining) in [("reference", a), ("candidate", b)] {
            if !remaining.is_empty() {
                return Err(format!("line {count}: {side}: trailing bytes after frame"));
            }
        }
        offset += reference.len();
    }
    if count == 0 {
        return Err("both traces are empty".into());
    }
    Ok((count, offset))
}

async fn run() -> Result<(), String> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [direction, reference, candidate] = args.as_slice() else {
        return Err(USAGE.into());
    };
    let sizes = match direction.to_str() {
        Some("from-client") => Some(&FROM_CLIENT),
        Some("from-server") => Some(&FROM_SERVER),
        Some("trace") => None,
        _ => return Err(USAGE.into()),
    };
    let reference = load(reference.as_ref()).map_err(|e| format!("reference: {e}"))?;
    let candidate = load(candidate.as_ref()).map_err(|e| format!("candidate: {e}"))?;
    let (frames, bytes) = match sizes {
        Some(sizes) => (
            compare(&reference, &candidate, sizes).await?,
            reference.len(),
        ),
        None => compare_trace(&reference, &candidate).await?,
    };
    println!("Matched {frames} frames ({bytes} bytes)");
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs2009_protocol::rt4::{frame, walk};

    #[tokio::test]
    async fn compares_client_encoder_with_independent_walk_bytes() {
        let reference = [93, 215, 5, 129, 12, 150, 12, 18];
        let mut encoded = frame(93, &[], &FROM_CLIENT).unwrap();
        encoded.extend(frame(215, &walk(3222, 3218, true), &FROM_CLIENT).unwrap());
        assert_eq!(compare(&reference, &encoded, &FROM_CLIENT).await, Ok(2));
    }

    #[tokio::test]
    async fn server_fixed_and_two_byte_lengths_report_only_first_offset() {
        let mut reference = vec![11, 7, 225, 1, 0];
        reference.extend([0xab; 256]);
        assert_eq!(compare(&reference, &reference, &FROM_SERVER).await, Ok(2));
        let mut candidate = reference.clone();
        candidate[9..11].fill(0xcd);
        assert_eq!(
            compare(&reference, &candidate, &FROM_SERVER)
                .await
                .unwrap_err(),
            "frame 2 at stream offset 2: opcode 225 differs at body offset 4 (stream offset 9)"
        );
    }

    #[tokio::test]
    async fn reports_opcode_length_and_asymmetric_endings() {
        for (a, b, message) in [
            (&[93][..], &[17][..], "expected opcode 93, got 17"),
            (&[215, 0], &[215, 1, 9], "expected length 0, got 1"),
            (&[93], &[93, 17], "extra candidate frame"),
            (&[93, 17], &[93], "missing candidate frame"),
        ] {
            assert!(compare(a, b, &FROM_CLIENT)
                .await
                .unwrap_err()
                .contains(message));
        }
    }

    #[tokio::test]
    async fn rejects_even_identical_malformed_or_empty_inputs() {
        for bytes in [&[][..], &[0], &[215], &[215, 2, 1], &[3, 1]] {
            assert!(compare(bytes, bytes, &FROM_CLIENT).await.is_err());
        }
        assert!(compare(&[225, 0, 0], &[225, 0], &FROM_SERVER)
            .await
            .unwrap_err()
            .contains("candidate opcode 225"));
    }

    #[tokio::test]
    async fn caps_even_empty_body_frames() {
        let frames = vec![93; MAX_FRAMES + 1];
        assert!(compare(&frames, &frames, &FROM_CLIENT)
            .await
            .unwrap_err()
            .contains("exceeds"));
    }

    #[tokio::test]
    async fn trace_preserves_interleaving_and_decoded_offsets() {
        let reference = b"C 5d\nS 0b01\nC d705810c960c12\nS e10000\n";
        let candidate = b"C 5D\r\nS 0B01\r\nC D705810C960C12\r\nS E10000";
        assert_eq!(compare_trace(reference, candidate).await, Ok((4, 13)));
        let reordered = b"C 5d\nC d705810c960c12\nS 0b01\nS e10000\n";
        assert_eq!(
            compare_trace(reference, reordered).await.unwrap_err(),
            "line 2: expected from-server, got from-client"
        );
        let changed = b"C 5d\nS 0b01\nC d705810c960c13\nS e10000\n";
        assert_eq!(compare_trace(reference, changed).await.unwrap_err(), "line 3 (from-client) at stream offset 3: opcode 215 differs at body offset 4 (stream offset 9)");
    }

    #[tokio::test]
    async fn trace_rejects_invalid_boundaries_and_non_frame_data() {
        for bad in [
            "", "C 5d5d", "C d70581", "S e100", "S 0b", "C 00", "X 5d", "C ", "C 0", "C gg",
            "C 5d\n\n", "C 5d 00",
        ] {
            assert!(
                compare_trace(bad.as_bytes(), bad.as_bytes()).await.is_err(),
                "{bad:?}"
            );
        }
        for (a, b, expected) in [
            ("C 5d\nS 0b01", "C 5d", "line 2: missing candidate frame"),
            ("C 5d", "C 5d\nS 0b01", "line 2: extra candidate frame"),
            (
                "C 5d",
                "C 5d5d",
                "line 1: candidate: trailing bytes after frame",
            ),
            ("C 5d", "C PRIVATE", "line 1: candidate: invalid hex frame"),
        ] {
            assert_eq!(
                compare_trace(a.as_bytes(), b.as_bytes()).await.unwrap_err(),
                expected
            );
        }
    }
}
