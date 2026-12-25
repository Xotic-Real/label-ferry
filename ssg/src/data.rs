//! Tables that pages show and that anyone may download: each is written as a table on its page, and as a CSV
//! file and a JSON file.

use crate::csv;
use crate::json;
use crate::json::Json;
use crate::markdown;
use crate::markdown::Block;

#[derive(Debug, Clone, PartialEq)]
pub struct Dataset {
    /// The name of its files, as in `/data/NAME.csv`.
    pub name: String,
    pub title: String,
    pub description: String,
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl Dataset {
    /// The table as a page shows it. A header or a cell may hold inline Markdown.
    pub fn table(&self) -> Block {
        markdown::table(self.header.clone(), self.rows.clone())
    }

    /// The same with only some of its columns, in the order asked for.
    pub fn table_of(&self, columns: &[String]) -> Result<Block, String> {
        let mut places: Vec<usize> = Vec::new();
        for column in columns {
            match self.header.iter().position(|name| name == column) {
                Some(place) => places.push(place),
                None => return Err(format!("the table '{}' has no column called '{column}'", self.name)),
            }
        }
        let mut rows: Vec<Vec<String>> = Vec::new();
        for row in &self.rows {
            rows.push(places.iter().map(|place| row[*place].clone()).collect());
        }
        Ok(markdown::table(columns.to_vec(), rows))
    }

    pub fn csv(&self) -> String {
        csv::write(&self.header, &self.rows)
    }

    /// The table as JSON: what it is, its columns, and each row as a list in the columns' order.
    pub fn json(&self, source: &str) -> String {
        let list = |cells: &Vec<String>| Json::List(cells.iter().map(|cell| json::text(cell)).collect());
        json::pretty(&json::object(vec![
            ("name", json::text(&self.name)),
            ("title", json::text(&self.title)),
            ("description", json::text(&self.description)),
            ("source", json::text(source)),
            ("columns", list(&self.header)),
            ("rows", Json::List(self.rows.iter().map(list).collect())),
        ]))
    }

    /// Whether every row has a cell for each column.
    pub fn is_rectangular(&self) -> bool {
        !self.header.is_empty() && self.rows.iter().all(|row| row.len() == self.header.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(cells: &[&str]) -> Vec<String> {
        cells.iter().map(|cell| String::from(*cell)).collect()
    }

    #[test]
    fn a_dataset_in_each_form() {
        let set = Dataset {
            name: String::from("sample"),
            title: String::from("A sample"),
            description: String::from("Two rows."),
            header: row(&["Wallet", "Notes"]),
            rows: vec![row(&["One", "a, b"]), row(&["Two", ""])],
        };
        assert!(set.is_rectangular());
        assert_eq!(set.table(), markdown::table(set.header.clone(), set.rows.clone()));
        assert_eq!(set.table_of(&row(&["Notes"])), Ok(markdown::table(row(&["Notes"]), vec![row(&["a, b"]), row(&[""])])));
        assert!(set.table_of(&row(&["Colour"])).is_err());
        assert_eq!(set.csv(), "Wallet,Notes\r\nOne,\"a, b\"\r\nTwo,\r\n");
        let json = set.json("https://example.org/tables/a/");
        assert!(json.contains("\"columns\": [\n    \"Wallet\","), "{json}");
        assert!(json.contains("[\n      \"One\",\n      \"a, b\"\n    ]"), "{json}");
        let mut ragged = set.clone();
        ragged.rows[1].pop();
        assert!(!ragged.is_rectangular());
    }
}
