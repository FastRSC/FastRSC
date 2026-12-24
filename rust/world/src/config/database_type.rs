use fastrsc_java::{number, string};

use crate::shape::Dump;

/// `database/DatabaseType.java`: the store a world's characters live in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DatabaseType {
    #[default]
    Mysql,
    Sqlite,
}

impl DatabaseType {
    /// The constant's Java name.
    pub fn name(self) -> &'static str {
        match self {
            DatabaseType::Mysql => "MYSQL",
            DatabaseType::Sqlite => "SQLITE",
        }
    }

    /// `DatabaseType.resolveType`: the name in any case, else a type number, else SQLite. A number other than 0 or 1
    /// is MySQL (`DatabaseType.java:22-24`), and a missing key is SQLite.
    pub fn resolve(r#type: Option<&str>) -> DatabaseType {
        let Some(r#type) = r#type else { return DatabaseType::Sqlite };
        // Upstream upper-cases in the default locale.
        match string::to_upper_case(r#type).as_str() {
            "MYSQL" => DatabaseType::Mysql,
            "SQLITE" => DatabaseType::Sqlite,
            _ => match number::parse_int(r#type, 10) {
                Ok(1) => DatabaseType::Sqlite,
                Ok(_) => DatabaseType::Mysql,
                Err(_) => DatabaseType::Sqlite,
            },
        }
    }
}

impl Dump for DatabaseType {
    fn dump(&self, out: &mut String) {
        out.push_str(self.name());
    }
}
