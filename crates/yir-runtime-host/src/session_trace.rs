use std::fmt::Arguments;
use std::io::{self, Write};

// The window and the packaged application inherit the same stderr but have
// different process-local locks. Submit each short trace, including LF, as
// one buffer instead of writing each formatting fragment separately.
pub(super) fn emit(record: Arguments<'_>) {
    let _ = write_record(io::stderr().lock(), record);
}

fn write_record(mut out: impl Write, record: Arguments<'_>) -> io::Result<()> {
    out.write_all(format!("nuis: {record}\n").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Writes(Vec<Vec<u8>>);

    impl Write for Writes {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.push(bytes.to_vec());
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn window_close_and_provider_finish_each_write_one_complete_record() {
        let mut out = Writes::default();
        let (event, seq, kind, count) = ("empty", 8, "finish", 4);
        write_record(&mut out, format_args!("window_pool={event} seq={seq}")).unwrap();
        write_record(&mut out, format_args!("provider_request={kind}:{count}")).unwrap();
        assert_eq!(
            out.0,
            [
                b"nuis: window_pool=empty seq=8\n".as_slice(),
                b"nuis: provider_request=finish:4\n".as_slice(),
            ]
        );
    }
}
