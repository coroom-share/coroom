use super::*;

pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(len)?;
        let out = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(out)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take(4)?.try_into().ok().map(u32::from_be_bytes)
    }

    fn i32(&mut self) -> Option<i32> {
        self.take(4)?.try_into().ok().map(i32::from_be_bytes)
    }

    fn i64(&mut self) -> Option<i64> {
        self.take(8)?.try_into().ok().map(i64::from_be_bytes)
    }
}

pub(crate) struct Header {
    version: u8,
    isutcnt: usize,
    isstdcnt: usize,
    leapcnt: usize,
    timecnt: usize,
    typecnt: usize,
    charcnt: usize,
}

pub(crate) fn header(reader: &mut Reader<'_>) -> Option<Header> {
    if reader.take(4)? != b"TZif" {
        return None;
    }
    let version = reader.take(1)?[0];
    reader.take(15)?;
    let mut count = || reader.u32().map(|n| n as usize);
    Some(Header {
        version,
        isutcnt: count()?,
        isstdcnt: count()?,
        leapcnt: count()?,
        timecnt: count()?,
        typecnt: count()?,
        charcnt: count()?,
    })
}

pub fn tzif_offset(bytes: &[u8], unix_s: i64) -> Option<i64> {
    let mut reader = Reader { bytes, at: 0 };
    let mut head = header(&mut reader)?;
    let mut time_len = 4;
    if head.version >= b'2' {
        let v1 = head.timecnt * 5
            + head.typecnt * 6
            + head.charcnt
            + head.leapcnt * 8
            + head.isstdcnt
            + head.isutcnt;
        reader.take(v1)?;
        head = header(&mut reader)?;
        time_len = 8;
    }
    let mut times = Vec::with_capacity(head.timecnt);
    for _ in 0..head.timecnt {
        times.push(if time_len == 8 {
            reader.i64()?
        } else {
            i64::from(reader.i32()?)
        });
    }
    let indices = reader.take(head.timecnt)?.to_vec();
    let mut offsets = Vec::with_capacity(head.typecnt);
    for _ in 0..head.typecnt {
        offsets.push(i64::from(reader.i32()?));
        reader.take(2)?;
    }
    reader.take(head.charcnt + head.leapcnt * (time_len + 4) + head.isstdcnt + head.isutcnt)?;
    let footer = if time_len == 8 {
        let rest = reader.bytes.get(reader.at..).unwrap_or_default();
        std::str::from_utf8(rest)
            .ok()
            .and_then(|text| text.strip_prefix('\n'))
            .and_then(|text| text.split('\n').next())
            .filter(|text| !text.is_empty())
            .and_then(PosixTz::parse)
    } else {
        None
    };
    let last = times.partition_point(|&at| at <= unix_s);
    if last == times.len()
        && let Some(footer) = footer
    {
        return Some(footer.offset(unix_s));
    }
    if last == 0 {
        return offsets.first().copied();
    }
    let index = usize::from(*indices.get(last - 1)?);
    offsets.get(index).copied()
}
