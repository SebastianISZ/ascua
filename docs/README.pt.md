<div align="center">

<img src="../marca/ascua-256.png" alt="Ascua" width="112">

# Ascua

Personalize a barra de tarefas, controle o som e veja como está seu computador. Um só programa pequeno para Windows, sem anúncios, sem contas e sem internet.

<a href="../README.md">Español</a> · <a href="README.en.md">English</a> · <b>Português</b>

<a href="https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-Setup.exe"><img src="imagenes/pt/descargar.png" alt="Baixar para Windows" height="52"></a>

[Versão portátil (ZIP)](https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-portable.zip) · [Todas as versões](https://github.com/SebastianISZ/ascua/releases)

</div>

![Área de trabalho com o Ascua: painel de monitoramento, barra de tarefas em ilhas e mixer de som](imagenes/pt/escritorio.webp)

<p align="center"><sub>Janelas reais do Ascua sobre uma área de trabalho de exemplo, com dados inventados.</sub></p>

## O que é o Ascua?

O Ascua é um aplicativo gratuito para Windows que reúne em um só lugar o que normalmente exige três programas: mudar a aparência da barra de tarefas, ajustar o volume de cada aplicativo e ver na área de trabalho como o computador está funcionando. Você o controla pela raposa ao lado do relógio.

## Para que serve?

- **Barra de tarefas.** Oito estilos: normal, transparente, vidro, sólido, ilhas, pílulas, flutuante e abas. Os que a recortam têm uma borda fina. Tem três níveis de transparência e pode se ocultar enquanto você não a usa.
- **Painel.** Na área de trabalho, com hora, processador, memória, placa de vídeo, todos os discos, rede, bateria e os programas que mais gastam. Fica onde você quiser, em três tamanhos, e pode desenhar o último minuto.
- **Som.** Mixer ao lado do relógio com o volume de cada aplicativo. A roda do mouse o altera e o clique do meio silencia.
- **Aparência.** Tema claro, escuro ou o do Windows, e um tom de cor a seu gosto.
- **Perfis.** Guarde até três formas de ter o Ascua, como Trabalho e Jogo, e troque com um clique.
- **Avisos e atalhos.** Uma notificação se o computador esquentar ou um disco encher, e atalhos de teclado. Vêm desligados.
- **Economia.** Pausa sozinho quando algo o cobre ou há um jogo em tela cheia.

## As janelas

<table>
<tr><td width="50%" align="center"><img src="imagenes/pt/piezas.webp" alt="Painel, mixer e menu da raposa" width="100%"><br><sub>Painel, mixer e menu da raposa</sub></td><td width="50%" align="center"><img src="imagenes/pt/temas.webp" alt="Tema claro e escuro" width="100%"><br><sub>Tema claro e escuro</sub></td></tr>
<tr><td align="center"><img src="imagenes/pt/perfiles.webp" alt="Perfis" width="100%"><br><sub>Perfis</sub></td><td align="center"><img src="imagenes/pt/avisos.webp" alt="Avisos e atalhos" width="100%"><br><sub>Avisos e atalhos</sub></td></tr>
<tr><td align="center"><img src="imagenes/pt/general.webp" alt="Idioma, inicialização e privacidade" width="100%"><br><sub>Idioma, inicialização e privacidade</sub></td><td align="center"><img src="imagenes/pt/instalador.webp" alt="O instalador" width="100%"><br><sub>O instalador</sub></td></tr>
</table>

## Idiomas

Espanhol, inglês e português. Usa o idioma do Windows, e você pode mudá-lo em **Geral**.

## Downloads

| Arquivo | Para que serve |
| :--- | :--- |
| [`Ascua-Setup.exe`](https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-Setup.exe) | **Instalador para Windows. É o que quase todo mundo precisa.** |
| [`Ascua-portable.zip`](https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-portable.zip) | Os arquivos do programa sem instalar: descompacte e abra `ascua.exe`. |
| [`SHA256SUMS.txt`](https://github.com/SebastianISZ/ascua/releases/latest/download/SHA256SUMS.txt) | Códigos para conferir se o download está intacto. |

## Instalar

1. Baixe [**Ascua-Setup.exe**](https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-Setup.exe) e abra.
2. Aceite a licença, clique em **Instalar** e dê a permissão que o Windows pede.
3. Procure a raposa ao lado do relógio. Se não aparecer, está na seta de ícones ocultos.

> [!NOTE]
> **O Windows pode mostrar «O Windows protegeu o seu computador» ou «Editor desconhecido».** Isso acontece com programas novos que não têm um certificado comercial pago. Se você baixou desta página, clique em **Mais informações** e depois em **Executar assim mesmo**. Você pode conferir o arquivo com os códigos de `SHA256SUMS.txt`:
>
> `Get-FileHash .\Ascua-Setup.exe`

O mesmo arquivo serve para atualizar e mantém seus ajustes. Para remover: Configurações, Aplicativos, Ascua, Desinstalar. Prefere não instalar nada? Use a [versão portátil](https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-portable.zip).

## Requisitos

- Windows 11 de 64 bits. Também instala no Windows 10 (versão 2004 ou posterior), mas não foi testado nele.
- Foi testado em um só computador de mesa, com processador AMD e um monitor. A bateria e o segundo monitor estão programados, mas sem teste.
- A temperatura e a ventoinha lidas da placa-mãe só são oferecidas em placas ASUS com o chip NCT6798D. São ativadas em **Desempenho** e o Windows pede permissão.

## Privacidade e segurança

- Não usa internet, não envia dados e não exige conta. Só guarda seus ajustes no seu computador.
- Não instala drivers, não modifica outros programas e só lê os sensores: nunca escreve neles.
- Escrito em Rust sem bibliotecas de terceiros. O código está aqui para qualquer pessoa revisar.

## Feito com

| Parte | Tecnologia |
| :--- | :--- |
| Programa, painel e instalador | **Rust** (edição 2021), sem bibliotecas externas |
| Janelas e desenho | API do Windows: Win32, GDI e DWM |
| Som e leituras do computador | Core Audio, PDH e WMI, do Windows |
| Compilar e empacotar | PowerShell |

## Compilar o código

É preciso Windows e Rust para `x86_64-pc-windows-gnu`. Se o Rust estiver em uma pasta própria, indique-a em `ASCUA_RUST`. Os comentários do código estão em espanhol.

```powershell
powershell -ExecutionPolicy Bypass -File codigo\construir.ps1         # compila e deixa os programas em app\
powershell -ExecutionPolicy Bypass -File distribucion\empaquetar.ps1  # monta o instalador em distribucion\build\
cargo test --release                                                  # testes (dentro de codigo\)
```

| Pasta | Conteúdo |
| :--- | :--- |
| [`codigo`](../codigo) | Código em Rust, ícones e scripts para compilar |
| [`distribucion`](../distribucion) | Instalador, assinatura, guia de uso e licenças de terceiros |
| [`docs`](../docs) | Imagens e esta página em outros idiomas |
| [`marca`](../marca) | Logotipo |

## Licença

Criado por **Ryu**. © 2026 Ryu. Todos os direitos reservados. Você pode usá-lo de graça e ler o código; não pode vendê-lo nem publicar cópias. Ver [LICENSE](../LICENSE) e as [licenças de terceiros](../distribucion/LICENCIAS-DE-TERCEROS.txt).

Windows é uma marca da Microsoft. O Ascua não é afiliado à Microsoft, ASUS nem AMD.
