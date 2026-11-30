use std::io::BufWriter;
use std::io::Write;

pub struct ProgressBar {
    bar_size: usize,

    total: usize,
    current: usize,
    last_persentage: i32,
}

impl ProgressBar {
    pub fn new(total: usize, bar_size: usize) -> Self {
        Self {
            bar_size: bar_size,
            total: total,
            current: 0,
            last_persentage: -1,
        }
    }

    pub fn process_bar(
        &mut self,
        out: &mut BufWriter<std::io::StdoutLock>,
        current: usize,
        precision: usize,
    ) {
        self.current = current;

        let scale = 10usize.pow(precision as u32);
        let pct = self.current * 100 * scale / self.total;
        if self.last_persentage >= pct as i32 {
            return;
        }

        let fill = self.current * self.bar_size / self.total;
        let bar = "=".repeat(fill) + &" ".repeat(self.bar_size - fill);
        write!(
            out,
            "\x1b[2KProgress [{b}] {p:.precision$}%\r",
            b = bar,
            p = pct as f32 / scale as f32
        )
        .expect("ERROR: unable to write to stdout");
        if pct == 100 * scale {
            write!(out, "\n").expect("ERROR: unable to write to stdout");
        }
        out.flush().expect("ERROR: unable to flush the stdout.");
        self.last_persentage = pct as i32;
    }
}
