use std::{error::Error, fmt, fs, path::Path};

use rusqlite::{Connection, Result};

const DATABASE_PATH: &str = "data/projectcontrol.db";

#[derive(Debug)]
pub enum DatabaseError {
    Io(std::io::Error),
    Sqlite(rusqlite::Error),
}

impl fmt::Display for DatabaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "Erro ao preparar o diretório do banco: {error}"),
            Self::Sqlite(error) => write!(f, "Erro ao inicializar o banco SQLite: {error}"),
        }
    }
}

impl Error for DatabaseError {}

impl From<rusqlite::Error> for DatabaseError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

pub fn initialize() -> Result<Connection, DatabaseError> {
    let path = Path::new(DATABASE_PATH);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(DatabaseError::Io)?;
    }

    let connection = Connection::open(path)?;
    initialize_connection(&connection)?;
    Ok(connection)
}

pub fn initialize_connection(connection: &Connection) -> Result<()> {
    connection.execute_batch(
        "
        PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS products (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nome TEXT NOT NULL,
            descricao TEXT NOT NULL,
            caminho_foto TEXT,
            quantidade INTEGER NOT NULL CHECK (quantidade >= 0),
            estoque_minimo INTEGER NOT NULL CHECK (estoque_minimo >= 0)
        );

        CREATE TABLE IF NOT EXISTS stock_movements (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            produto_id INTEGER NOT NULL REFERENCES products(id),
            tipo TEXT NOT NULL CHECK (tipo IN ('Entrada', 'Saida')),
            quantidade INTEGER NOT NULL CHECK (quantidade > 0),
            motivo TEXT NOT NULL,
            data_hora INTEGER NOT NULL
        );
        ",
    )
}
