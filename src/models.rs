use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Product {
    pub id: u64,
    pub nome: String,
    pub descricao: String,
    pub caminho_foto: Option<String>,
    pub quantidade: u32,
    pub estoque_minimo: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoMovimento {
    Entrada,
    Saida,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockMovement {
    pub id: u64,
    pub produto_id: u64,
    pub tipo: TipoMovimento,
    pub quantidade: u32,
    pub motivo: String,
    pub data_hora: SystemTime,
}
