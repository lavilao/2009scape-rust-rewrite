//! Compare two offline, single-direction streams of plain RT4 gameplay frames.
use rs2009_protocol::rt4::{read_frame, sizes::*};
use std::{env, fs, io::Read, path::Path, process::ExitCode};

const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_FRAMES: usize = 250_000;
const USAGE: &str = "usage: rt4_diff from-client|from-server REFERENCE CANDIDATE";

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
        let opcode = match (reference.first(), candidate.first()) {
            (None, _) => return Err(format!("{}: extra candidate frame", position())),
            (_, None) => return Err(format!("{}: missing candidate frame", position())),
            (Some(a), Some(b)) if a != b => {
                return Err(format!("{}: expected opcode {a}, got {b}", position()))
            }
            (Some(&op), _) => op,
        };
        let (_, expected) = read_frame(&mut reference, sizes)
            .await
            .map_err(|e| format!("{}: reference opcode {opcode}: {e}", position()))?;
        let (_, actual) = read_frame(&mut candidate, sizes)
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
    }
    if count == 0 {
        return Err("both streams are empty".into());
    }
    Ok(count)
}

async fn run() -> Result<(), String> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [direction, reference, candidate] = args.as_slice() else {
        return Err(USAGE.into());
    };
    let sizes = match direction.to_str() {
        Some("from-client") => &FROM_CLIENT,
        Some("from-server") => &FROM_SERVER,
        _ => return Err(USAGE.into()),
    };
    let reference = load(reference.as_ref()).map_err(|e| format!("reference: {e}"))?;
    let candidate = load(candidate.as_ref()).map_err(|e| format!("candidate: {e}"))?;
    let frames = compare(&reference, &candidate, sizes).await?;
    println!("Matched {frames} frames ({} bytes)", reference.len());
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
}
