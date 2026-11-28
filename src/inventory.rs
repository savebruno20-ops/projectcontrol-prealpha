use std::{
    error::Error,
    fmt,
    time::{SystemTime, UNIX_EPOCH},
};

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::{
    database::initialize_connection,
    models::{Product, StockMovement, TipoMovimento},
};

pub struct Inventory {
    connection: Connection,
}

impl Inventory {
    pub fn new(connection: Connection) -> Result<Self, InventoryError> {
        initialize_connection(&connection)?;
        Ok(Self { connection })
    }
}

#[derive(Debug)]
pub enum InventoryError {
    Database(rusqlite::Error),
    ProdutoNaoEncontrado(u64),
    SaldoInsuficiente { disponivel: u32, solicitado: u32 },
    QuantidadeInvalida,
    EstoqueExcedido,
    DataHoraInvalida,
}

impl fmt::Display for InventoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(error) => write!(f, "Erro no banco de dados: {error}"),
            Self::ProdutoNaoEncontrado(id) => write!(f, "Produto {id} não encontrado"),
            Self::SaldoInsuficiente {
                disponivel,
                solicitado,
            } => write!(
                f,
                "Saldo insuficiente: disponível {disponivel}, solicitado {solicitado}"
            ),
            Self::QuantidadeInvalida => write!(f, "A quantidade deve ser maior que zero"),
            Self::EstoqueExcedido => write!(f, "A quantidade excede o limite suportado"),
            Self::DataHoraInvalida => write!(f, "Não foi possível registrar a data e hora"),
        }
    }
}

impl Error for InventoryError {}

impl From<rusqlite::Error> for InventoryError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}

pub fn cadastrar_produto(
    inventory: &Inventory,
    nome: String,
    descricao: String,
    caminho_foto: Option<String>,
    quantidade: u32,
    estoque_minimo: u32,
) -> Result<u64, InventoryError> {
    inventory.connection.execute(
        "INSERT INTO products (nome, descricao, caminho_foto, quantidade, estoque_minimo)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![nome, descricao, caminho_foto, quantidade, estoque_minimo],
    )?;
    to_u64(inventory.connection.last_insert_rowid())
}

pub fn buscar_produto_por_nome(
    inventory: &Inventory,
    nome: &str,
) -> Result<Option<Product>, InventoryError> {
    inventory
        .connection
        .query_row(
            "SELECT id, nome, descricao, caminho_foto, quantidade, estoque_minimo
             FROM products WHERE nome = ?1 ORDER BY id LIMIT 1",
            [nome],
            product_from_row,
        )
        .optional()
        .map_err(Into::into)
}

pub fn listar_produtos(inventory: &Inventory) -> Result<Vec<Product>, InventoryError> {
    let mut statement = inventory.connection.prepare(
        "SELECT id, nome, descricao, caminho_foto, quantidade, estoque_minimo
         FROM products ORDER BY id",
    )?;
    let products = statement
        .query_map([], product_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(products)
}

pub fn listar_movimentacoes(inventory: &Inventory) -> Result<Vec<StockMovement>, InventoryError> {
    let mut statement = inventory.connection.prepare(
        "SELECT id, produto_id, tipo, quantidade, motivo, data_hora
         FROM stock_movements ORDER BY id",
    )?;
    let movements = statement
        .query_map([], |row| {
            let tipo: String = row.get(2)?;
            let data_hora: i64 = row.get(5)?;
            Ok(StockMovement {
                id: row.get(0)?,
                produto_id: row.get(1)?,
                tipo: match tipo.as_str() {
                    "Entrada" => TipoMovimento::Entrada,
                    "Saida" => TipoMovimento::Saida,
                    _ => {
                        return Err(rusqlite::Error::InvalidColumnType(
                            2,
                            "tipo".to_string(),
                            rusqlite::types::Type::Text,
                        ));
                    }
                },
                quantidade: row.get(3)?,
                motivo: row.get(4)?,
                data_hora: UNIX_EPOCH
                    .checked_add(std::time::Duration::from_secs(data_hora as u64))
                    .ok_or_else(|| {
                        rusqlite::Error::InvalidColumnType(
                            5,
                            "data_hora".to_string(),
                            rusqlite::types::Type::Integer,
                        )
                    })?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(movements)
}

pub fn registrar_entrada(
    inventory: &mut Inventory,
    produto_id: u64,
    quantidade: u32,
    motivo: String,
) -> Result<(), InventoryError> {
    if quantidade == 0 {
        return Err(InventoryError::QuantidadeInvalida);
    }

    let transaction = inventory.connection.transaction()?;
    let atual = quantidade_atual(&transaction, produto_id)?;
    let nova_quantidade = atual
        .checked_add(quantidade)
        .ok_or(InventoryError::EstoqueExcedido)?;
    transaction.execute(
        "UPDATE products SET quantidade = ?1 WHERE id = ?2",
        params![nova_quantidade, produto_id],
    )?;
    inserir_movimentacao(
        &transaction,
        produto_id,
        TipoMovimento::Entrada,
        quantidade,
        motivo,
    )?;
    transaction.commit()?;
    Ok(())
}

pub fn registrar_saida(
    inventory: &mut Inventory,
    produto_id: u64,
    quantidade: u32,
    motivo: String,
) -> Result<(), InventoryError> {
    if quantidade == 0 {
        return Err(InventoryError::QuantidadeInvalida);
    }

    let transaction = inventory.connection.transaction()?;
    let atual = quantidade_atual(&transaction, produto_id)?;
    if quantidade > atual {
        return Err(InventoryError::SaldoInsuficiente {
            disponivel: atual,
            solicitado: quantidade,
        });
    }
    transaction.execute(
        "UPDATE products SET quantidade = ?1 WHERE id = ?2",
        params![atual - quantidade, produto_id],
    )?;
    inserir_movimentacao(
        &transaction,
        produto_id,
        TipoMovimento::Saida,
        quantidade,
        motivo,
    )?;
    transaction.commit()?;
    Ok(())
}

pub fn produtos_com_estoque_baixo(inventory: &Inventory) -> Result<Vec<Product>, InventoryError> {
    let mut statement = inventory.connection.prepare(
        "SELECT id, nome, descricao, caminho_foto, quantidade, estoque_minimo
         FROM products WHERE quantidade <= estoque_minimo ORDER BY id",
    )?;
    let products = statement
        .query_map([], product_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(products)
}

fn product_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Product> {
    Ok(Product {
        id: row.get(0)?,
        nome: row.get(1)?,
        descricao: row.get(2)?,
        caminho_foto: row.get(3)?,
        quantidade: row.get(4)?,
        estoque_minimo: row.get(5)?,
    })
}

fn quantidade_atual(transaction: &Transaction<'_>, produto_id: u64) -> Result<u32, InventoryError> {
    transaction
        .query_row(
            "SELECT quantidade FROM products WHERE id = ?1",
            [produto_id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or(InventoryError::ProdutoNaoEncontrado(produto_id))
}

fn inserir_movimentacao(
    transaction: &Transaction<'_>,
    produto_id: u64,
    tipo: TipoMovimento,
    quantidade: u32,
    motivo: String,
) -> Result<(), InventoryError> {
    let data_hora = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| InventoryError::DataHoraInvalida)?
        .as_secs();
    let data_hora = i64::try_from(data_hora).map_err(|_| InventoryError::DataHoraInvalida)?;
    let tipo = match tipo {
        TipoMovimento::Entrada => "Entrada",
        TipoMovimento::Saida => "Saida",
    };
    transaction.execute(
        "INSERT INTO stock_movements (produto_id, tipo, quantidade, motivo, data_hora)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![produto_id, tipo, quantidade, motivo, data_hora],
    )?;
    Ok(())
}

fn to_u64(value: i64) -> Result<u64, InventoryError> {
    u64::try_from(value).map_err(|_| InventoryError::EstoqueExcedido)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::initialize_connection;

    fn novo_estoque() -> Inventory {
        let connection = Connection::open_in_memory().unwrap();
        initialize_connection(&connection).unwrap();
        Inventory::new(connection).unwrap()
    }

    fn novo_produto(inventory: &Inventory, quantidade: u32, estoque_minimo: u32) -> u64 {
        cadastrar_produto(
            inventory,
            "Produto de teste".to_string(),
            "Descrição".to_string(),
            None,
            quantidade,
            estoque_minimo,
        )
        .unwrap()
    }

    #[test]
    fn cadastra_e_lista_produto() {
        let inventory = novo_estoque();
        let id = novo_produto(&inventory, 10, 2);

        let produtos = listar_produtos(&inventory).unwrap();
        assert_eq!(produtos.len(), 1);
        assert_eq!(produtos[0].id, id);
        assert_eq!(produtos[0].quantidade, 10);
    }

    #[test]
    fn baixa_atualiza_saldo_e_registra_movimentacao() {
        let mut inventory = novo_estoque();
        let id = novo_produto(&inventory, 10, 2);

        registrar_saida(&mut inventory, id, 4, "Venda".to_string()).unwrap();

        assert_eq!(listar_produtos(&inventory).unwrap()[0].quantidade, 6);
        let movimentacoes = listar_movimentacoes(&inventory).unwrap();
        assert_eq!(movimentacoes.len(), 1);
        assert_eq!(movimentacoes[0].tipo, TipoMovimento::Saida);
    }

    #[test]
    fn bloqueia_baixa_maior_que_saldo_sem_alterar_estoque() {
        let mut inventory = novo_estoque();
        let id = novo_produto(&inventory, 3, 1);

        let result = registrar_saida(&mut inventory, id, 4, "Venda".to_string());

        assert!(matches!(
            result,
            Err(InventoryError::SaldoInsuficiente {
                disponivel: 3,
                solicitado: 4
            })
        ));
        assert_eq!(listar_produtos(&inventory).unwrap()[0].quantidade, 3);
        assert!(listar_movimentacoes(&inventory).unwrap().is_empty());
    }

    #[test]
    fn detecta_produtos_no_limite_minimo_ou_abaixo() {
        let inventory = novo_estoque();
        novo_produto(&inventory, 2, 2);
        novo_produto(&inventory, 1, 2);
        novo_produto(&inventory, 3, 2);

        let baixos = produtos_com_estoque_baixo(&inventory).unwrap();

        assert_eq!(baixos.len(), 2);
        assert!(baixos.iter().all(|produto| produto.quantidade <= 2));
    }

    #[test]
    fn entrada_persiste_quantidade_e_movimentacao() {
        let mut inventory = novo_estoque();
        let id = novo_produto(&inventory, 2, 1);

        registrar_entrada(&mut inventory, id, 3, "Reposição".to_string()).unwrap();

        assert_eq!(listar_produtos(&inventory).unwrap()[0].quantidade, 5);
        assert_eq!(
            listar_movimentacoes(&inventory).unwrap()[0].tipo,
            TipoMovimento::Entrada
        );
    }
}
