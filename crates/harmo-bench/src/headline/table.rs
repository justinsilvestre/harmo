//! A plain-text table: a first column of row labels, then right-aligned cells under column labels.

use crate::bootstrap::Interval;

pub struct Table {
    title: String,
    columns: Vec<String>,
    rows: Vec<(String, Vec<String>)>,
}

impl Table {
    /// Starts a table whose first column is headed by `title`.
    pub fn new(title: &str, columns: Vec<String>) -> Table {
        Table { title: title.to_string(), columns, rows: vec![] }
    }

    pub fn row(&mut self, label: &str, cells: Vec<String>) {
        self.rows.push((label.to_string(), cells));
    }

    pub fn render(&self) -> String {
        let first =
            self.rows.iter().map(|(label, _)| label.len()).chain([self.title.len()]).max().unwrap_or(0);
        let width = |column: usize| {
            let cells =
                self.rows.iter().filter_map(|(_, cells)| cells.get(column)).map(|cell| cell.chars().count());
            cells.chain([self.columns[column].len()]).max().unwrap_or(0)
        };
        let widths: Vec<usize> = (0..self.columns.len()).map(width).collect();
        let line = |label: &str, cells: &[String]| {
            let cells: String = widths
                .iter()
                .enumerate()
                .map(|(column, &w)| format!("   {:>w$}", cells.get(column).map_or("", String::as_str)))
                .collect();
            format!("{label:<first$}{cells}").trim_end().to_string() + "\n"
        };
        let header = line(&self.title, &self.columns);
        header + &self.rows.iter().map(|(label, cells)| line(label, cells)).collect::<String>()
    }
}

/// Formats values to the given numbers of decimals, a value that cannot be computed as a dash.
pub fn value_cells(values: &[f64], decimals: &[usize]) -> Vec<String> {
    values.iter().zip(decimals).map(|(&value, &d)| number(value, d, false)).collect()
}

/// Formats a change with its interval, such as `+2.1 [+1.3, +2.9]`.
pub fn interval_cell(interval: &Interval, decimals: usize) -> String {
    let [change, low, high] =
        [interval.change, interval.low, interval.high].map(|v| number(v, decimals, true));
    format!("{change} [{low}, {high}]")
}

fn number(value: f64, decimals: usize, signed: bool) -> String {
    match (value.is_finite(), signed) {
        (false, _) => "-".to_string(),
        // A change that rounds to zero is written without a sign.
        (true, true) if format!("{:.decimals$}", value.abs()).trim_start_matches(['0', '.']).is_empty() => {
            format!("{:.decimals$}", 0.0)
        }
        (true, true) => format!("{value:+.decimals$}"),
        (true, false) => format!("{value:.decimals$}"),
    }
}
