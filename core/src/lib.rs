//! `cemv-core`: o motor do CEMV (índice, busca, quadro, specs, hooks, guarda...).
//! Comentários que dizem "porte de `scripts/x.py`" ou comparam com o Python se referem ao motor em Python que existiu até a 0.10
//! e foi removido; ele está na tag git `python-final`.

pub mod semana;
pub mod pend;
pub mod vault;
pub mod nota;
pub mod texto;
pub mod indice;
pub mod busca;
pub mod disco;
pub mod specs;
pub mod quadro;
pub mod quadro_ui;
pub mod specs_ui;
pub mod notas_ui;
pub mod repos;
pub mod painel;
pub mod conciliar;
pub mod mapa;
pub mod sessao;
pub mod checagem;
pub mod consultas;
pub mod args;
pub mod cli;
pub mod cli_quadro;
pub mod cli_specs;
pub mod grafo;
pub mod cli_memoria;
pub mod cli_reconcile;
pub mod cli_auto;
pub mod detectar;
pub mod modelos;
pub mod preparar;
pub mod perfil;
pub mod guard;
pub mod cli_main;
pub mod orcamento;
pub mod avaliar;
pub mod solucoes;

mod duplicatas;
mod prevencao;
mod contexto;
mod contradicoes;
mod obsoletos;
mod versoes;
pub mod vetores;
pub mod tela;
pub mod retomar;
pub mod regras;
pub mod boasvindas;
pub mod preparar_projeto;
mod assistente;
