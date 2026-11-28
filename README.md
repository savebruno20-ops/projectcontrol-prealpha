# ProjectControl (Pre-Alpha)

Aplicativo de controle de estoque para pequenos negócios e pequenas empresas.

O núcleo de estoque usa SQLite local em `data/projectcontrol.db`; o diretório e
as tabelas são criados automaticamente na primeira execução. Rode `cargo run`
para executar a demonstração ou `cargo test` para validar as operações.

Fotos de produtos são copiadas para `data/images/`, aceitando PNG, JPG, JPEG e
WebP. O caminho relativo é salvo no cadastro do produto.
