# Entre Linhas — Rust desktop

Aplicativo desktop nativo em Rust para criar realidades alternativas como um grafo rizomático. A interface visual segue o SVG do projeto: fundo creme `#FCF6B8`, barras pretas, controles coloridos e estrelas com a paleta do desenho. Mantém nós arrastáveis, conexões múltiplas, distâncias relativas à linha principal, timelines por realidade e salvamento local. O mapa inclui modos 2D, 2.5D, 3D e faces X–Y/X–Z/Z–Y, grade com coordenadas sem limite fixo, zoom, tela cheia e movimento por setas nas vistas de face. A interface usa tipografia ampliada, controles de criação mais próximos e mensagem de salvamento compacta.

## Dados e privacidade

O projeto grava o arquivo `mapa.json` na pasta de dados locais do usuário (`%LOCALAPPDATA%/EntreLinhas/mapa.json` no Windows). A conexão com Notion é opcional: quando você toca **Sincronizar Notion**, os dados do mapa são enviados ao banco pessoal **Entre Linhas — Realidades**. O token da integração é armazenado no Cofre de Credenciais do Windows, fora do código e do JSON do mapa.

## Abrir sem iniciar pelo CMD

Para configurar o uso diário por duplo clique, extraia a pasta do projeto para um local fixo no computador e dê dois cliques em `Configurar-Atalho.bat`. Na primeira execução, o script compila o app em modo release (ou atualiza a compilação), cria `Entre Linhas.lnk` na área de trabalho e abre o app. Depois, basta usar esse atalho: ele abre o executável diretamente, sem precisar rodar `cargo run` nem abrir o CMD.

Mantenha a pasta do projeto no mesmo local depois de criar o atalho; se movê-la, rode o `Configurar-Atalho.bat` de novo para atualizar o atalho. O mapa e a credencial do Notion ficam fora da pasta do projeto e não são removidos por esse processo.

## Instalar como app no Windows

O projeto inclui um instalador Inno Setup. Depois que ele for gerado, basta executar `Entre-Linhas-Setup.exe`; ele instala no perfil do usuário, cria atalho no menu Iniciar e oferece um atalho opcional na área de trabalho. O instalador não apaga `%LOCALAPPDATA%\EntreLinhas\mapa.json` nem a credencial salva no Cofre do Windows quando o app é atualizado ou removido.

Para gerar o instalador sem abrir o PowerShell no uso diário, publique o código em um repositório GitHub, abra **Actions → Windows installer → Run workflow** e baixe o artefato `Entre-Linhas-Installer-Windows` quando o processo terminar. O arquivo `.exe` é produzido pela compilação no Windows; não foi possível gerá-lo nem testá-lo neste ambiente.

## Atualizações do app desktop

O app consulta a API pública de Releases deste repositório ao iniciar e também oferece **Verificar atualizações** no topo. Se houver uma versão posterior publicada, ele mostra o número da versão e abre o instalador oficial no navegador quando você escolhe baixar. A atualização não é silenciosa: feche o app e execute o instalador baixado para instalar por cima. Os dados em `%LOCALAPPDATA%\EntreLinhas\mapa.json` e a credencial do Notion no Cofre do Windows ficam fora da pasta do programa.

**Primeira ativação:** o instalador de teste do Actions não é uma Release. A partir da versão `0.2.2`, você pode editar nome, Evento Nexus e distância de cada realidade, além de excluir realidades (exceto a Linha Principal). Ao excluir, os laços ligados também são removidos.

Para publicar uma versão: aumente `version` em `Cargo.toml` seguindo SemVer, faça commit e push para `main`, crie uma tag Git correspondente (por exemplo `v0.2.2`) e envie essa tag (`git push origin v0.2.2`). O GitHub Actions compila o app e o instalador e publica `Entre-Linhas-Setup.exe` no GitHub Release. A tag sem `v` deve corresponder exatamente à versão do Cargo.toml. A versão em `Cargo.toml` deve ser maior que a release anterior.

A instalação requer confirmação manual no Windows. O app não baixa nem executa atualizadores por conta própria.

## Compilar no Windows

1. Instale o Rust pelo instalador oficial: https://www.rust-lang.org/tools/install
2. Instale as ferramentas C++ do Visual Studio Build Tools se o compilador pedir.
3. Abra PowerShell nesta pasta e execute:

```powershell
cargo run --release
```

Para gerar o executável sem abrir a janela imediatamente:

```powershell
cargo build --release
```

O binário será `target\release\entre-linhas.exe`.

## O que já funciona

- Criar realidades independentes, com nome, Evento Nexus e distância; o botão Big Bang pede confirmação antes de criar.
- Conectar cada realidade a várias outras, sem estrutura de árvore, tanto ao criar quanto na aba Conexões.
- Alternar entre 2D comum, 2.5D, 3D completo e faces X–Y, X–Z e Z–Y.
- Grade cartesiana infinita visualmente, coordenadas com sinal, eixo de origem, zoom e tela cheia. Scroll de trackpad orbita o 3D; Ctrl/⌘ + scroll aproxima/afasta.
- Arrastar nós em qualquer vista e mover o selecionado com setas nas vistas de face (Shift + seta dá passo maior). As coordenadas passam a ser salvas localmente.
- Estrelas indicam quantidade de laços, pontas e cores da paleta do SVG; a física posiciona nós não movidos manualmente.
- Criar, reordenar e remover eventos na aba Linha do Tempo da ficha da realidade.
- Salvar e carregar o mapa automaticamente no computador; botão para salvar imediatamente.
- Sincronizar manualmente com o Notion: o app atualiza páginas com o mesmo App ID e importa entradas novas do banco. Se um ID já existir nos dois lados, prevalece a versão local do app. Exclusões locais não são propagadas ao Notion.

Este repositório não inclui chaves, tokens ou credenciais. O instalador não empacota nenhum token.

## Preparar Notion

1. Abra [Minhas integrações](https://www.notion.so/my-integrations) e crie uma integração interna com leitura e escrita de conteúdo.
2. No Notion, compartilhe o banco [Entre Linhas — Realidades](https://app.notion.com/p/43b032218cfd81269b97c55da43eaab1) com essa integração.
3. No app, clique em **Conectar Notion**, cole o token interno no campo protegido e escolha **Guardar token**. Espere aparecer “Token guardado no Cofre de Credenciais do Windows”; se você já guardou no build antigo, faça isto de novo no app recém-compilado. Não envie o token pelo chat nem o coloque em `main.rs`.
4. Clique em **Sincronizar Notion** quando quiser enviar o estado local e importar entradas novas.

O armazenamento do token usa o Windows Credential Manager via `keyring` com o recurso `windows-native`; o build antigo sem esse recurso pode não ter persistido a credencial.

A sincronização usa internet e pode esperar alguns segundos. Ela atualiza itens locais existentes no Notion; em caso de conflito para um mesmo App ID, a cópia local prevalece. Uma linha nova no banco é importada. Apagar uma realidade local não apaga a linha do Notion.


## Fonte Boris

A pasta `assets` já está incluída no projeto. Coloque nela o arquivo da fonte com o nome `Boris.ttf` ou `Boris.otf`; o app tenta carregá-lo automaticamente ao abrir. Sem o arquivo, continua usando a fonte padrão do egui. A fonte em si não veio embutida no SVG nem neste projeto; confira a licença do arquivo que você conseguir.

**Verificação:** a cópia foi editada neste ambiente, mas não compilada aqui porque o compilador Rust/Cargo não está disponível. No Windows, execute `cargo run --release` e confira o layout, criação, conexões, timeline, conexão Notion e carregamento do mapa em `%LOCALAPPDATA%\EntreLinhas\mapa.json`.
