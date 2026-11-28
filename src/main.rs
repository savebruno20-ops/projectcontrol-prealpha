pub mod database;
pub mod inventory;
pub mod media;
pub mod models;

use inventory::{
    Inventory, buscar_produto_por_nome, cadastrar_produto, listar_produtos,
    produtos_com_estoque_baixo, registrar_entrada, registrar_saida,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let connection = database::initialize()?;
    let mut estoque = Inventory::new(connection)?;
    let existente = buscar_produto_por_nome(&estoque, "Caderno")?;
    let (produto_id, produto_novo) = match existente {
        Some(produto) => (produto.id, false),
        None => (
            cadastrar_produto(
                &estoque,
                "Caderno".to_string(),
                "Caderno universitário".to_string(),
                None,
                0,
                3,
            )?,
            true,
        ),
    };

    if produto_novo {
        println!("Produto cadastrado (id: {produto_id}):");
        registrar_entrada(&mut estoque, produto_id, 5, "Estoque inicial".to_string())?;
        registrar_saida(
            &mut estoque,
            produto_id,
            3,
            "Venda de demonstração".to_string(),
        )?;
    } else {
        println!("Produto de demonstração existente (id: {produto_id}):");
    }

    for produto in listar_produtos(&estoque)? {
        println!(
            "{} — quantidade: {}, mínimo: {}",
            produto.nome, produto.quantidade, produto.estoque_minimo
        );
    }

    println!("\nAlerta de estoque baixo:");
    for produto in produtos_com_estoque_baixo(&estoque)? {
        println!(
            "{}: {} unidades (mínimo: {})",
            produto.nome, produto.quantidade, produto.estoque_minimo
        );
    }
    Ok(())
}
