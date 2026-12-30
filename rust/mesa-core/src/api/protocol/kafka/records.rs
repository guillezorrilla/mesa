//! Kafka magic 2, uncompressed JSON values. No tombstones or control batches.
use super::{BAD, number, take};

fn crc32c(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 0 {
                crc >> 1
            } else {
                (crc >> 1) ^ 0x82f63b78
            };
        }
    }
    !crc
}

fn length(out: &mut Vec<u8>, size: usize) {
    let mut n = size << 1;
    while n >= 128 {
        out.push(n as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
}

pub(super) fn encode(text: &str) -> Vec<u8> {
    let mut record = vec![0, 0, 0, 1]; // attributes, timestamp delta, offset delta, null key
    length(&mut record, text.len());
    record.extend(text.as_bytes());
    record.push(0); // headers
    let mut batch = vec![0; 61];
    batch[12..16].fill(255); // no leader epoch
    batch[16] = 2;
    let now = crate::shared::state::now_ms().to_be_bytes();
    batch[27..35].copy_from_slice(&now);
    batch[35..43].copy_from_slice(&now);
    batch[43..57].fill(255); // no producer id, epoch or sequence
    batch[60] = 1;
    length(&mut batch, record.len());
    batch.extend(record);
    let size = batch.len() as i32 - 12;
    batch[8..12].copy_from_slice(&size.to_be_bytes());
    let crc = crc32c(&batch[21..]);
    batch[17..21].copy_from_slice(&crc.to_be_bytes());
    batch
}

fn varint(input: &mut &[u8]) -> Result<i64, String> {
    let mut value = 0u64;
    for shift in (0..64).step_by(7) {
        let byte = take(input, 1)?[0];
        if shift == 63 && byte > 1 {
            return Err(BAD.into());
        }
        value |= u64::from(byte & 127) << shift;
        if byte < 128 {
            return Ok((value >> 1) as i64 ^ -((value & 1) as i64));
        }
    }
    Err(BAD.into())
}

fn field<'a>(input: &mut &'a [u8], nullable: bool) -> Result<&'a [u8], String> {
    let n = varint(input)?;
    if nullable && n == -1 {
        return Ok(&[]);
    }
    take(input, n.try_into().map_err(|_| BAD)?)
}

pub(super) fn decode(
    mut data: &[u8],
    start: i64,
    mut accept: impl FnMut(i64, &str) -> Result<bool, String>,
) -> Result<(), String> {
    // A broker cuts the last batch at the byte limit. The caller fetches it again from its offset
    // and refuses a reply that made no progress.
    while data.len() >= 12 {
        let base = i64::from_be_bytes(number(&mut data)?);
        let size = i32::from_be_bytes(number(&mut data)?);
        if i64::from(size) > data.len() as i64 {
            return Ok(());
        }
        let mut batch = take(&mut data, size as usize)?;
        take(&mut batch, 4)?;
        if base < 0
            || take(&mut batch, 1)?[0] != 2
            || u32::from_be_bytes(number(&mut batch)?) != crc32c(batch)
        {
            return Err(BAD.into());
        }
        if i16::from_be_bytes(number(&mut batch)?) & !8 != 0 {
            return Err("Use uncompressed, non-transactional Kafka records.".into());
        }
        let last = i32::from_be_bytes(number(&mut batch)?);
        take(&mut batch, 30)?;
        let count = i32::from_be_bytes(number(&mut batch)?);
        if count < 0 {
            return Err(BAD.into());
        }
        for _ in 0..count {
            let mut record = field(&mut batch, false)?;
            take(&mut record, 1)?;
            varint(&mut record)?;
            let delta = varint(&mut record)?;
            if !(0..=i64::from(last)).contains(&delta) {
                return Err(BAD.into());
            }
            let at = base.checked_add(delta).ok_or(BAD)?;
            field(&mut record, true)?;
            let value = field(&mut record, false)?;
            let headers = varint(&mut record)?;
            if headers < 0 {
                return Err(BAD.into());
            }
            for _ in 0..headers {
                field(&mut record, false)?;
                field(&mut record, true)?;
            }
            if !record.is_empty() {
                return Err(BAD.into());
            }
            if at < start {
                continue;
            }
            let text = std::str::from_utf8(value).map_err(|_| BAD)?;
            if !accept(at, text)? {
                return Ok(());
            }
        }
        if !batch.is_empty() {
            return Err(BAD.into());
        }
    }
    Ok(())
}

#[test]
fn kafka_checksum_and_corrupted_record() {
    assert_eq!(crc32c(b"123456789"), 0xe3069283);
    let mut batch = encode("42");
    batch[61] ^= 1;
    assert!(decode(&batch, 0, |_, _| panic!("corrupt record escaped")).is_err());
}

#[test]
fn kafka_batch_cut_at_the_byte_limit_keeps_the_whole_ones() {
    let whole = encode("42");
    for cut in 0..whole.len() {
        let mut seen = vec![];
        let data = [&whole[..], &whole[..cut]].concat();
        decode(&data, 0, |at, text| {
            seen.push((at, text.to_owned()));
            Ok(true)
        })
        .unwrap();
        assert_eq!(seen, [(0, "42".to_owned())]);
    }
}
