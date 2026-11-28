use std::{error::Error, fmt, time::SystemTime};

use crate::models::{Product, StockMovement, TipoMovimento};

#[derive(Debug)]
pub struct Inventory {
    produtos: Vec<Product>,
    movimentacoes: Vec<StockMovement>,
    proximo_produto_id: u64,
    proxima_movimentacao_id: u64,
}

impl Inventory {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Default for Inventory {
    fn default() -> Self {
        Self {
            produtos: Vec::new(),
            movimentacoes: Vec::new(),
            proximo_produto_id: 1,
            proxima_movimentacao_id: 1,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum InventoryError {
    ProdutoNaoEncontrado(u64),
    SaldoInsuficiente { disponivel: u32, solicitado: u32 },
    QuantidadeInvalida,
    EstoqueExcedido,
}

impl fmt::Display for InventoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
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
        }
    }
}

impl Error for InventoryError {}

pub fn cadastrar_produto(
    inventory: &mut Inventory,
    nome: String,
    descricao: String,
    caminho_foto: Option<String>,
    quantidade: u32,
    estoque_minimo: u32,
) -> u64 {
    let id = inventory.proximo_produto_id;
    inventory.proximo_produto_id += 1;
    inventory.produtos.push(Product {
        id,
        nome,
        descricao,
        caminho_foto,
        quantidade,
        estoque_minimo,
    });
    id
}

pub fn listar_produtos(inventory: &Inventory) -> &[Product] {
    &inventory.produtos
}

pub fn listar_movimentacoes(inventory: &Inventory) -> &[StockMovement] {
    &inventory.movimentacoes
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

    let produto = inventory
        .produtos
        .iter_mut()
        .find(|produto| produto.id == produto_id)
        .ok_or(InventoryError::ProdutoNaoEncontrado(produto_id))?;
    produto.quantidade = produto
        .quantidade
        .checked_add(quantidade)
        .ok_or(InventoryError::EstoqueExcedido)?;

    registrar_movimentacao(inventory, produto_id, TipoMovimento::Entrada, quantidade, motivo);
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

    let produto = inventory
        .produtos
        .iter_mut()
        .find(|produto| produto.id == produto_id)
        .ok_or(InventoryError::ProdutoNaoEncontrado(produto_id))?;
    if quantidade > produto.quantidade {
        return Err(InventoryError::SaldoInsuficiente {
            disponivel: produto.quantidade,
            solicitado: quantidade,
        });
    }
    produto.quantidade -= quantidade;

    registrar_movimentacao(inventory, produto_id, TipoMovimento::Saida, quantidade, motivo);
    Ok(())
}

pub fn produtos_com_estoque_baixo(inventory: &Inventory) -> Vec<&Product> {
    inventory
        .produtos
        .iter()
        .filter(|produto| produto.quantidade <= produto.estoque_minimo)
        .collect()
}

fn registrar_movimentacao(
    inventory: &mut Inventory,
    produto_id: u64,
    tipo: TipoMovimento,
    quantidade: u32,
    motivo: String,
) {
    let id = inventory.proxima_movimentacao_id;
    inventory.proxima_movimentacao_id += 1;
    inventory.movimentacoes.push(StockMovement {
        id,
        produto_id,
        tipo,
        quantidade,
        motivo,
        data_hora: SystemTime::now(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn novo_produto(inventory: &mut Inventory, quantidade: u32, estoque_minimo: u32) -> u64 {
        cadastrar_produto(
            inventory,
            "Produto de teste".to_string(),
            "Descrição".to_string(),
            None,
            quantidade,
            estoque_minimo,
        )
    }

    #[test]
    fn cadastra_e_lista_produto() {
        let mut inventory = Inventory::new();
        let id = novo_produto(&mut inventory, 10, 2);

        assert_eq!(listar_produtos(&inventory).len(), 1);
        assert_eq!(listar_produtos(&inventory)[0].id, id);
        assert_eq!(listar_produtos(&inventory)[0].quantidade, 10);
    }

    #[test]
    fn baixa_atualiza_saldo_e_registra_movimentacao() {
        let mut inventory = Inventory::new();
        let id = novo_produto(&mut inventory, 10, 2);

        registrar_saida(&mut inventory, id, 4, "Venda".to_string()).unwrap();

        assert_eq!(listar_produtos(&inventory)[0].quantidade, 6);
        assert_eq!(listar_movimentacoes(&inventory).len(), 1);
        assert_eq!(
            listar_movimentacoes(&inventory)[0].tipo,
            TipoMovimento::Saida
        );
    }

    #[test]
    fn bloqueia_baixa_maior_que_saldo_sem_alterar_estoque() {
        let mut inventory = Inventory::new();
        let id = novo_produto(&mut inventory, 3, 1);

        let result = registrar_saida(&mut inventory, id, 4, "Venda".to_string());

        assert_eq!(
            result,
            Err(InventoryError::SaldoInsuficiente {
                disponivel: 3,
                solicitado: 4
            })
        );
        assert_eq!(listar_produtos(&inventory)[0].quantidade, 3);
        assert!(listar_movimentacoes(&inventory).is_empty());
    }

    #[test]
    fn detecta_produtos_no_limite_minimo_ou_abaixo() {
        let mut inventory = Inventory::new();
        novo_produto(&mut inventory, 2, 2);
        novo_produto(&mut inventory, 1, 2);
        novo_produto(&mut inventory, 3, 2);

        let baixos = produtos_com_estoque_baixo(&inventory);

        assert_eq!(baixos.len(), 2);
        assert!(baixos.iter().all(|produto| produto.quantidade <= 2));
    }
}
