pub mod inventory;
pub mod models;

use inventory::{
    cadastrar_produto, listar_produtos, produtos_com_estoque_baixo, registrar_entrada,
    registrar_saida, Inventory,
};

fn main() {
    let mut estoque = Inventory::new();

    let produto_id = cadastrar_produto(
        &mut estoque,
        "Caderno".to_string(),
        "Caderno universitário".to_string(),
        None,
        0,
        3,
    );
    println!("Produto cadastrado (id: {produto_id}):");

    registrar_entrada(&mut estoque, produto_id, 5, "Estoque inicial".to_string())
        .expect("A entrada de estoque deve ser válida");

    for produto in listar_produtos(&estoque) {
        println!(
            "{} — quantidade: {}, mínimo: {}",
            produto.nome, produto.quantidade, produto.estoque_minimo
        );
    }

    registrar_saida(&mut estoque, produto_id, 3, "Venda".to_string())
        .expect("A baixa de estoque deve ser válida");

    println!("\nAlerta de estoque baixo:");
    for produto in produtos_com_estoque_baixo(&estoque) {
        println!(
            "{}: {} unidades (mínimo: {})",
            produto.nome, produto.quantidade, produto.estoque_minimo
        );
    }
}
