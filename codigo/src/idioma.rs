//! Idiomas de Ascua: español (el del codigo), ingles y portugues de Brasil.
//! `Lienzo` y el panel pasan por `t` todo lo que escriben: un texto fijo se traduce solo con estar en la tabla. Los que
//! llevan datos se arman con `t` en su sitio. Lo que no esta en la tabla (nombres de programas, cifras) sale tal cual.

use std::cell::Cell;

// El 0 es el de Windows.
pub const ES: u8 = 1;
pub const EN: u8 = 2;
pub const PT: u8 = 3;
/// Claves en `ascua.cfg`, por numero de idioma.
pub const CLAVES: [&str; 4] = ["", "es", "en", "pt"];

thread_local! {
    // Solo dibuja el hilo de las ventanas.
    static ACTUAL: Cell<u8> = const { Cell::new(ES) };
    #[cfg(test)]
    pub static VISTOS: std::cell::RefCell<std::collections::BTreeSet<String>> = const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
    #[cfg(test)]
    pub static CAJAS: std::cell::RefCell<Vec<(f64, f64, f64, f64, String)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Idioma para un identificador de Windows: los que no estan se ven en ingles.
fn de_windows(id: u16) -> u8 {
    match id & 0x3FF {
        0x0A => ES,
        0x16 => PT,
        _ => EN,
    }
}

pub fn elegir(i: u8) {
    ACTUAL.set(if (ES..=PT).contains(&i) { i } else { de_windows(unsafe { crate::win::GetUserDefaultUILanguage() }) });
}

pub fn actual() -> u8 {
    ACTUAL.get()
}

pub fn t(s: &str) -> &str {
    #[cfg(test)]
    VISTOS.with(|v| _ = v.borrow_mut().insert(s.to_string()));
    let i = actual();
    if i == ES {
        return s;
    }
    TEXTOS.iter().find(|f| f.0 == s).map_or(s, |f| if i == EN { f.1 } else { f.2 })
}

/// Cifra con la coma o el punto y el signo de porcentaje de cada idioma.
pub fn cifra(s: String) -> String {
    match actual() {
        ES => s.replace('.', ","),
        PT => s.replace('.', ",").replace(" %", "%"),
        _ => s.replace(" %", "%"),
    }
}

/// Parte de un documento con los tres idiomas, uno detras de otro y separados por `=====[ idioma ]=====`.
#[allow(dead_code)] // solo el instalador
pub fn seccion(doc: &str) -> String {
    let partes: Vec<&str> = doc.split("\n=====[ ").collect();
    let p = partes.get(actual() as usize - 1).or(partes.first()).copied().unwrap_or("");
    let p = p.split_once("]=====").map_or(p, |x| x.1);
    p.trim_start_matches('\u{feff}').trim().to_string()
}

#[rustfmt::skip]
const TEXTOS: &[(&str, &str, &str)] = &[
    // Ventana de gestion y desplegable
    ("Mirador", "Dashboard", "Painel"),
    ("Barra de tareas", "Taskbar", "Barra de tarefas"),
    ("Sonido", "Sound", "Som"),
    ("Apariencia", "Appearance", "Aparência"),
    ("Rendimiento", "Performance", "Desempenho"),
    ("General", "General", "Geral"),
    ("Elige qué secciones muestra", "Choose which sections it shows", "Escolha quais seções ele mostra"),
    ("Disco", "Disk", "Disco"),
    ("Red", "Network", "Rede"),
    ("Procesos", "Processes", "Processos"),
    ("Estilo", "Style", "Estilo"),
    ("Abrir", "Open", "Abrir"),
    ("Mezclador", "Mixer", "Mixer"),
    ("Abrir gestión", "Open settings", "Abrir configurações"),
    ("Bloq Mayús activo", "Caps Lock on", "Caps Lock ativado"),
    ("Bloq Mayús apagado", "Caps Lock off", "Caps Lock desativado"),
    ("Teclado", "Keyboard", "Teclado"),
    ("Mayúsculas activadas", "Uppercase enabled", "Maiúsculas ativadas"),
    ("Mayúsculas desactivadas", "Uppercase disabled", "Maiúsculas desativadas"),
    ("Español", "Spanish", "Espanhol"),
    ("Portugués", "Portuguese", "Português"),
    ("Inglés", "English", "Inglês"),
    ("Francés", "French", "Francês"),
    ("Alemán", "German", "Alemão"),
    ("Italiano", "Italian", "Italiano"),
    ("Ruso", "Russian", "Russo"),
    ("Japonés", "Japanese", "Japonês"),
    ("Coreano", "Korean", "Coreano"),
    ("Chino", "Chinese", "Chinês"),
    ("Otro idioma", "Other layout", "Outro idioma"),
    ("Salir", "Exit", "Sair"),
    ("Normal", "Normal", "Normal"),
    ("Como la trae Windows", "The way Windows ships it", "Como vem no Windows"),
    ("Transparente", "Transparent", "Transparente"),
    ("Transparencia", "Transparency", "Transparência"),
    ("Ninguna", "None", "Nenhuma"),
    ("Suave", "Light", "Leve"),
    ("Media", "Medium", "Média"),
    ("Alta", "High", "Alta"),
    ("Se ve tu fondo de pantalla detrás", "Your wallpaper shows through", "Seu papel de parede aparece atrás"),
    ("Vidrio", "Glass", "Vidro"),
    ("Translúcida, con un toque de tu color", "Translucent, with a touch of your color", "Translúcida, com um toque da sua cor"),
    ("Sólido", "Solid", "Sólido"),
    ("Un solo color, el de tu tono", "A single color, from your tint", "Uma só cor, a do seu tom"),
    ("Islas", "Islands", "Ilhas"),
    ("Bloques separados sobre tu fondo de pantalla", "Separate blocks over your wallpaper", "Blocos separados sobre o papel de parede"),
    ("Píldoras", "Pills", "Pílulas"),
    ("Bloques con los extremos redondos", "Blocks with fully rounded ends", "Blocos com as pontas arredondadas"),
    ("Flotante", "Floating", "Flutuante"),
    ("Una sola pieza separada de los bordes", "One piece, away from the edges", "Uma só peça, longe das bordas"),
    ("Pestañas", "Tabs", "Abas"),
    ("Bloques pegados al borde de la pantalla", "Blocks attached to the screen edge", "Blocos presos à borda da tela"),
    ("Cápsula", "Capsule", "Cápsula"),
    ("Una barra continua con extremos redondos", "A continuous bar with rounded ends", "Uma barra contínua com pontas redondas"),
    ("Cristal", "Crystal", "Cristal"),
    ("Islas con brillo de vidrio y tu acento", "Islands with glass sheen and your accent", "Ilhas com brilho de vidro e seu destaque"),
    ("Cinta", "Ribbon", "Fita"),
    ("Una pieza continua pegada al borde", "One continuous piece along the screen edge", "Uma peça contínua presa à borda"),
    ("Arco", "Arch", "Arco"),
    ("Bloques suaves con fino contorno de color", "Soft blocks with a thin accent border", "Blocos suaves com fina borda colorida"),
    ("PERSONALIZAR", "CUSTOMIZE", "PERSONALIZAR"),
    ("SISTEMA", "SYSTEM", "SISTEMA"),
    ("EN VIVO", "LIVE", "AO VIVO"),
    ("Panel de monitoreo del escritorio", "Desktop monitoring panel", "Painel de monitoramento da área de trabalho"),
    ("Visible", "Visible", "Visível"),
    ("Oculto", "Hidden", "Oculto"),
    ("{n} de 6 secciones", "{n} of 6 sections", "{n} de 6 seções"),
    ("SECCIONES VISIBLES", "VISIBLE SECTIONS", "SEÇÕES VISÍVEIS"),
    ("CPU y hilos", "CPU, threads", "CPU, threads"),
    ("Memoria", "Memory", "Memória"),
    ("El panel se detiene solo cuando no se ve. Se ajusta en Rendimiento.", "The panel pauses by itself when hidden. Change it in Performance.", "O painel pausa sozinho quando não é visto. Ajuste em Desempenho."),
    ("Así se ve", "This is how it looks", "Fica assim"),
    ("ESTILO", "STYLE", "ESTILO"),
    ("Ocultar mientras no se usa", "Hide while not in use", "Ocultar enquanto não é usada"),
    ("Ocultar barra", "Auto-hide taskbar", "Ocultar barra"),
    ("Aparece al llevar el ratón al borde.", "Shows when moving to the edge.", "Aparece ao levar o mouse à borda."),
    ("Inicio y Búsqueda", "Start and Search", "Iniciar e Pesquisa"),
    ("Vidrio traslúcido y margen.", "Translucent glass & margin.", "Vidro translúcido e margem."),
    ("Aparece al llevar el ratón al borde. Las ventanas usan toda la pantalla.", "Shows when the mouse reaches the edge. Windows use the full screen.", "Aparece ao levar o mouse à borda. As janelas usam a tela toda."),
    ("Si Ascua se cierra por un fallo, la barra vuelve sola a la normalidad.", "If Ascua ever crashes, the taskbar returns to normal by itself.", "Se o Ascua fechar por uma falha, a barra volta ao normal sozinha."),
    ("Mezclador junto al reloj", "Mixer next to the clock", "Mixer ao lado do relógio"),
    ("Un icono de altavoz abre el volumen de cada aplicación", "A speaker icon opens the volume of each app", "Um ícone de alto-falante abre o volume de cada aplicativo"),
    ("Abrir mezclador", "Open mixer", "Abrir mixer"),
    ("Dispositivos de sonido", "Sound devices", "Dispositivos de som"),
    ("CÓMO SE USA", "HOW TO USE IT", "COMO USAR"),
    ("Rueda del ratón", "Mouse wheel", "Roda do mouse"),
    ("Clic en el altavoz", "Click the speaker", "Clique no alto-falante"),
    ("Silencia y devuelve el sonido", "Mutes and unmutes", "Silencia e reativa o som"),
    ("Franja clara", "Light strip", "Faixa clara"),
    ("Se mueve con lo que suena", "Moves with the sound", "Move-se com o som"),
    ("Windows guarda los iconos nuevos en la flecha que está junto al reloj.", "Windows keeps new icons behind the arrow next to the clock.", "O Windows guarda os ícones novos na seta ao lado do relógio."),
    ("Tema y color de las ventanas de Ascua", "Theme and color of the Ascua windows", "Tema e cor das janelas do Ascua"),
    ("TEMA", "THEME", "TEMA"),
    ("Sincronizado", "Synced", "Sincronizado"),
    ("Sigue a Windows", "Follows Windows", "Segue o Windows"),
    ("Claro", "Light", "Claro"),
    ("Fondo crema", "Cream background", "Fundo creme"),
    ("Oscuro", "Dark", "Escuro"),
    ("Fondo carbón", "Charcoal background", "Fundo carvão"),
    ("TONO", "TINT", "TOM"),
    ("Automático", "Automatic", "Automático"),
    ("Sin tinte", "No tint", "Sem tom"),
    ("Violeta", "Violet", "Violeta"),
    ("Rosa", "Pink", "Rosa"),
    ("Naranja", "Orange", "Laranja"),
    ("Azul", "Blue", "Azul"),
    ("Verde", "Green", "Verde"),
    ("Turquesa", "Teal", "Turquesa"),
    ("Automático toma el color de tu fondo de pantalla.", "Automatic takes the color from your wallpaper.", "Automático usa a cor do seu papel de parede."),
    ("Colores originales de Ascua, sin mezclar.", "Original Ascua colors, untouched.", "Cores originais do Ascua, sem mistura."),
    ("Usas un tono propio escrito en ascua.cfg.", "You are using a custom tint from ascua.cfg.", "Você usa um tom próprio escrito no ascua.cfg."),
    ("Color fijo: no cambia aunque cambies el fondo de pantalla.", "Fixed color: it stays even if you change the wallpaper.", "Cor fixa: não muda mesmo que troque o papel de parede."),
    ("Lo que gasta Ascua y cuándo se detiene", "What Ascua uses and when it pauses", "O que o Ascua gasta e quando ele pausa"),
    ("Procesador de todo el equipo", "Processor, whole computer", "Processador do computador todo"),
    ("PROCESADOR, ÚLTIMAS LECTURAS", "PROCESSOR, LATEST READINGS", "PROCESSADOR, ÚLTIMAS LEITURAS"),
    ("AHORRO DE RECURSOS", "SAVING RESOURCES", "ECONOMIA DE RECURSOS"),
    ("Parar si algo lo tapa", "Pause when covered", "Pausar se algo o cobrir"),
    ("No mide ni dibuja si no se ve", "No measuring or drawing if hidden", "Não mede nem desenha oculto"),
    ("Parar con juegos", "Pause during games", "Pausar em jogos"),
    ("A pantalla completa", "In full screen", "Em tela cheia"),
    ("SENSORES DE LA PLACA", "MOTHERBOARD SENSORS", "SENSORES DA PLACA-MÃE"),
    ("Los lee Ascua directamente, sin programas extra", "Ascua reads them directly, no extra software", "O Ascua os lê diretamente, sem programas extras"),
    ("Activos", "On", "Ativos"),
    ("Tu placa los ofrece. Windows te pedirá permiso.", "Your board has them. Windows will ask for permission.", "Sua placa os oferece. O Windows pedirá permissão."),
    ("Activar", "Turn on", "Ativar"),
    ("Temperatura y ventilador del procesador", "Processor temperature and fan", "Temperatura e ventoinha do processador"),
    ("Solo lectura: Ascua nunca cambia nada en la placa.", "Read only: Ascua never changes anything on the board.", "Somente leitura: o Ascua nunca muda nada na placa."),
    ("Arranque, idioma y privacidad", "Startup, language and privacy", "Inicialização, idioma e privacidade"),
    ("Lo apagaste en Windows: se vuelve a encender allí", "You turned it off in Windows: turn it back on there", "Você desativou no Windows: reative por lá"),
    ("Abrir ajustes", "Open settings", "Abrir ajustes"),
    ("Ascua arranca sola al iniciar sesión", "Ascua starts by itself when you sign in", "O Ascua inicia sozinho ao entrar no Windows"),
    ("Abrir con Windows", "Start with Windows", "Abrir com o Windows"),
    ("ACERCA DE", "ABOUT", "SOBRE"),
    ("Versión", "Version", "Versão"),
    ("Creada por", "Created by", "Criado por"),
    ("Todos los derechos reservados.", "All rights reserved.", "Todos os direitos reservados."),
    ("Abrir carpeta de ajustes", "Open settings folder", "Abrir pasta de ajustes"),
    ("IDIOMA", "LANGUAGE", "IDIOMA"),
    ("El de Windows", "Same as Windows", "O do Windows"),
    // Mirador, perfiles y avisos (0.9)
    ("Discos", "Disks", "Discos"),
    ("Gráfica del último minuto", "Last minute graph", "Gráfico do último minuto"),
    ("Batería", "Battery", "Bateria"),
    ("enchufada", "plugged in", "na tomada"),
    ("POSICIÓN Y TAMAÑO", "POSITION AND SIZE", "POSIÇÃO E TAMANHO"),
    ("Pequeño", "Small", "Pequeno"),
    ("Grande", "Large", "Grande"),
    ("Mover con el ratón", "Move with the mouse", "Mover com o mouse"),
    ("Arrástralo donde quieras, también a otra pantalla.", "Drag it anywhere, even to another screen.", "Arraste para onde quiser, até para outra tela."),
    ("Arrastra el panel de borde naranja y suéltalo.", "Drag the panel with the orange edge and drop it.", "Arraste o painel de borda laranja e solte."),
    ("Posición", "Position", "Posição"),
    ("Tamaño", "Size", "Tamanho"),
    ("Tema", "Theme", "Tema"),
    ("Tono", "Tint", "Tom"),
    ("Idioma", "Language", "Idioma"),
    ("Arriba a la izquierda", "Top left", "No alto à esquerda"),
    ("Arriba a la derecha", "Top right", "No alto à direita"),
    ("Abajo a la izquierda", "Bottom left", "Embaixo à esquerda"),
    ("Abajo a la derecha", "Bottom right", "Embaixo à direita"),
    ("Perfiles", "Profiles", "Perfis"),
    ("Guarda cómo tienes Ascua y vuelve a dejarla así con un clic", "Save how Ascua looks now and bring it back with one click", "Guarde o jeito atual do Ascua e volte a ele com um clique"),
    ("Trabajo", "Work", "Trabalho"),
    ("Juego", "Gaming", "Jogo"),
    ("Descanso", "Rest", "Descanso"),
    ("En uso", "In use", "Em uso"),
    ("Vacío", "Empty", "Vazio"),
    ("Pon Ascua a tu gusto", "Set Ascua up your way", "Deixe o Ascua do seu jeito"),
    ("y guárdala aquí.", "and save it here.", "e guarde aqui."),
    ("Usar", "Use", "Usar"),
    ("Reemplazar", "Replace", "Substituir"),
    ("Pulsa otra vez", "Press again", "Clique de novo"),
    ("Guardar aquí", "Save here", "Guardar aqui"),
    ("Cada perfil recuerda la barra de tareas, el tema, el tono y el Mirador.", "Each profile remembers the taskbar, the theme, the tint and the Dashboard.", "Cada perfil lembra a barra de tarefas, o tema, o tom e o Painel."),
    ("También se eligen con clic derecho en el icono de Ascua, junto al reloj.", "You can also pick them by right-clicking the Ascua icon by the clock.", "Também dá para escolher com o botão direito no ícone do Ascua, junto ao relógio."),
    ("Avisos y atajos", "Alerts and shortcuts", "Avisos e atalhos"),
    ("Te avisa a tiempo y responde desde el teclado", "Warns you in time and answers to your keyboard", "Avisa a tempo e responde pelo teclado"),
    ("Temperatura alta", "High temperature", "Temperatura alta"),
    ("Si el procesador o la gráfica siguen calientes durante medio minuto", "If the processor or graphics card stays hot for half a minute", "Se o processador ou a placa de vídeo seguir quente por meio minuto"),
    ("Avisar desde", "Warn from", "Avisar a partir de"),
    ("Disco casi lleno", "Disk almost full", "Disco quase cheio"),
    ("Una vez por disco, cuando le queda poco espacio", "Once per disk, when it is running out of space", "Uma vez por disco, quando resta pouco espaço"),
    ("Probar aviso", "Test alert", "Testar aviso"),
    ("Sale como una notificación de Windows.", "It shows as a Windows notification.", "Aparece como uma notificação do Windows."),
    ("TECLADO", "KEYBOARD", "TECLADO"),
    ("Atajos de teclado", "Keyboard shortcuts", "Atalhos de teclado"),
    ("Funcionan desde cualquier programa", "They work from any program", "Funcionam em qualquer programa"),
    ("Otro programa ya usa Ctrl + Alt + Mayús + {a}. El resto funciona.", "Another program already uses Ctrl + Alt + Shift + {a}. The rest work.", "Outro programa já usa Ctrl + Alt + Shift + {a}. O resto funciona."),
    ("Buscar versión nueva", "Check for a new version", "Procurar nova versão"),
    ("Así te avisará Ascua", "This is how Ascua will warn you", "É assim que o Ascua vai avisar"),
    ("Todo está bien: es solo una prueba.", "Everything is fine: this is only a test.", "Está tudo bem: é só um teste."),
    ("El procesador está a {n} °C", "The processor is at {n} °C", "O processador está a {n} °C"),
    ("La gráfica está a {n} °C", "The graphics card is at {n} °C", "A placa de vídeo está a {n} °C"),
    ("Lleva medio minuto así. Revisa la ventilación o cierra lo que más usa.", "It has been like this for half a minute. Check the airflow or close heavy programs.", "Está assim há meio minuto. Veja a ventilação ou feche o que mais usa."),
    ("Queda poco espacio en {d}:", "Low space on {d}:", "Resta pouco espaço em {d}:"),
    ("Está al {n} %. Libera espacio para que Windows siga bien.", "It is {n} % full. Free up space to keep Windows running well.", "Está com {n} %. Libere espaço para o Windows continuar bem."),
    ("Minimizar", "Minimize", "Minimizar"),
    ("Silenciar", "Mute", "Silenciar"),
    // Mezclador, iconos junto al reloj y panel
    ("Dispositivos", "Devices", "Dispositivos"),
    ("Volumen general", "Main volume", "Volume geral"),
    ("Sin salida de sonido", "No sound output", "Sem saída de som"),
    ("APLICACIONES", "APPS", "APLICATIVOS"),
    ("Ninguna aplicación está usando el sonido", "No app is using sound", "Nenhum aplicativo está usando o som"),
    ("Silencio", "Muted", "Mudo"),
    ("Avisos de Windows", "Windows alerts", "Avisos do Windows"),
    ("Salida de sonido", "Sound output", "Saída de som"),
    ("Aplicación", "App", "Aplicativo"),
    ("Mirador apagado", "Dashboard is off", "Painel desligado"),
    ("En pausa: el panel no se ve", "Paused: the panel is hidden", "Em pausa: o painel não está visível"),
    ("Activo · 1 sección visible", "Active · 1 visible section", "Ativo · 1 seção visível"),
    ("Activo · {n} secciones visibles", "Active · {n} visible sections", "Ativo · {n} seções visíveis"),
    ("Sonido silenciado", "Sound muted", "Som silenciado"),
    ("Volumen", "Volume", "Volume"),
    ("Rueda: subir o bajar\nClic central: silenciar", "Wheel: up or down\nMiddle click: mute", "Roda: aumentar ou diminuir\nClique do meio: silenciar"),
    ("Mezclador de sonido", "Sound mixer", "Mixer de som"),
    ("Mezclador de sonido junto al reloj", "Sound mixer next to the clock", "Mixer de som ao lado do relógio"),
    ("Activar sensores de la placa (pide permiso)", "Turn on board sensors (asks for permission)", "Ativar sensores da placa (pede permissão)"),
    ("Salir de Ascua", "Exit Ascua", "Sair do Ascua"),
    ("sin dato", "no data", "sem dado"),
    ("activo {d} d {h} h", "up {d} d {h} h", "ativo {d} d {h} h"),
    ("Descarga", "Download", "Download"),
    ("Subida", "Upload", "Upload"),
    ("Procesos por CPU", "Processes by CPU", "Processos por CPU"),
    ("vida", "life", "vida"),
    ("núcleos", "cores", "núcleos"),
    ("Procesador", "Processor", "Processador"),
    // Instalador
    ("Sin cuentas y sin rastreo", "No accounts, no tracking", "Sem contas e sem rastreamento"),
    ("Actualizar Ascua", "Update Ascua", "Atualizar o Ascua"),
    ("Ya tienes esta versión: se repara y conserva tus ajustes.", "You already have this version: it repairs it and keeps your settings.", "Você já tem esta versão: ela é reparada e mantém seus ajustes."),
    ("Tienes la {v}. Tus ajustes se conservan.", "You have {v}. Your settings are kept.", "Você tem a {v}. Seus ajustes são mantidos."),
    ("Instalar Ascua", "Install Ascua", "Instalar o Ascua"),
    ("Personaliza tu Windows y mira cómo va tu equipo.", "Customize Windows and see how your computer is doing.", "Personalize o Windows e veja como está seu computador."),
    ("Está instalada en", "Installed in", "Instalado em"),
    ("Se instala en", "Installs to", "Instala em"),
    ("Cambiar", "Change", "Alterar"),
    ("Acceso directo en el escritorio", "Desktop shortcut", "Atalho na área de trabalho"),
    ("También queda en el menú Inicio", "It is also in the Start menu", "Também fica no menu Iniciar"),
    ("Acepto la licencia", "I accept the license", "Aceito a licença"),
    ("Leer licencias", "Read licenses", "Ler licenças"),
    ("Cancelar", "Cancel", "Cancelar"),
    ("Actualizar", "Update", "Atualizar"),
    ("Instalar", "Install", "Instalar"),
    ("Licencias", "Licenses", "Licenças"),
    ("De terceros", "Third party", "De terceiros"),
    ("Volver", "Back", "Voltar"),
    ("Quitando Ascua", "Removing Ascua", "Removendo o Ascua"),
    ("Actualizando", "Updating", "Atualizando"),
    ("Instalando", "Installing", "Instalando"),
    ("Tarda unos segundos. No apagues el equipo.", "It takes a few seconds. Do not turn off the computer.", "Leva alguns segundos. Não desligue o computador."),
    ("Ascua está lista", "Ascua is ready", "O Ascua está pronto"),
    ("La encuentras en el menú Inicio y junto al reloj.", "Find it in the Start menu and next to the clock.", "Ele está no menu Iniciar e ao lado do relógio."),
    ("Instalada en", "Installed in", "Instalado em"),
    ("Para quitarla: Configuración, Aplicaciones, Ascua.", "To remove it: Settings, Apps, Ascua.", "Para remover: Configurações, Aplicativos, Ascua."),
    ("Cerrar", "Close", "Fechar"),
    ("Abrir Ascua", "Open Ascua", "Abrir o Ascua"),
    ("Quitar Ascua", "Remove Ascua", "Remover o Ascua"),
    ("La barra de tareas vuelve a su aspecto de Windows.", "The taskbar goes back to its Windows look.", "A barra de tarefas volta à aparência do Windows."),
    ("Borrar también mis ajustes", "Delete my settings too", "Apagar também meus ajustes"),
    ("Si vuelves a instalarla, empezarás de cero", "If you install it again, you start fresh", "Se instalar de novo, começará do zero"),
    ("Quitar", "Remove", "Remover"),
    ("Ascua ya no está", "Ascua is gone", "O Ascua foi removido"),
    ("Gracias por probarla.", "Thanks for trying it.", "Obrigado por experimentar."),
    ("Se borraron también tus ajustes.", "Your settings were deleted too.", "Seus ajustes também foram apagados."),
    ("Tus ajustes se conservan por si vuelves.", "Your settings are kept in case you return.", "Seus ajustes ficam guardados caso volte."),
    ("No se pudo quitar", "Could not remove it", "Não foi possível remover"),
    ("No se pudo instalar", "Could not install it", "Não foi possível instalar"),
    ("Puedes intentarlo otra vez.", "You can try again.", "Você pode tentar de novo."),
    ("Tu equipo quedó como estaba.", "Your computer is as it was.", "Seu computador ficou como estava."),
    ("Reintentar", "Try again", "Tentar de novo"),
    ("Algo falló en Windows. Inténtalo otra vez.", "Something failed in Windows. Try again.", "Algo falhou no Windows. Tente de novo."),
    ("Elige Archivos de programa o un disco, como D:", "Pick Program Files or a drive, such as D:", "Use Arquivos de Programas ou um disco (D:)"),
    ("No hay espacio suficiente en esa unidad.", "There is not enough space on that drive.", "Não há espaço suficiente nessa unidade."),
    ("Ascua sigue abierta. Ciérrala y prueba otra vez.", "Ascua is still open. Close it and try again.", "O Ascua está aberto. Feche-o e tente de novo."),
    ("No se pudieron guardar los archivos.", "The files could not be saved.", "Não foi possível salvar os arquivos."),
    ("Falta el permiso de administrador.", "Administrator permission is missing.", "Falta a permissão de administrador."),
    ("Windows no dejó registrar la aplicación.", "Windows did not let the app register.", "O Windows não deixou registrar o aplicativo."),
    ("No se pudo quitar el lector de temperatura.", "Could not remove the temperature reader.", "Não foi possível remover o leitor."),
    ("Ocupa {a} · {b} libres", "Uses {a} · {b} free", "Ocupa {a} · {b} livres"),
    ("Esperando tu permiso", "Waiting for your permission", "Aguardando sua permissão"),
    ("No diste el permiso.", "Permission was not given.", "A permissão não foi dada."),
    ("Cerrando Ascua", "Closing Ascua", "Fechando o Ascua"),
    ("Quitando archivos", "Removing files", "Removendo arquivos"),
    ("Copiando archivos", "Copying files", "Copiando arquivos"),
    ("Registrando en Windows", "Registering with Windows", "Registrando no Windows"),
    ("Monitor y personalización de Windows", "Windows monitor and customization", "Monitor e personalização do Windows"),
    ("Dónde instalar Ascua", "Where to install Ascua", "Onde instalar o Ascua"),
    ("Ascua necesita Windows 11, o Windows 10 versión 2004 o posterior.", "Ascua needs Windows 11, or Windows 10 version 2004 or later.", "O Ascua precisa do Windows 11, ou do Windows 10 versão 2004 ou posterior."),
    ("Ascua no está instalada en este equipo.", "Ascua is not installed on this computer.", "O Ascua não está instalado neste computador."),
    ("Abajo", "Bottom", "Embaixo"),
    ("Arriba", "Top", "Em cima"),
    ("Izquierda", "Left", "Esquerda"),
    ("Derecha", "Right", "Direita"),
    ("Apagada", "Off", "Desligada"),
    ("No aparece", "Never shown", "Não aparece"),
    ("Se aparta", "Steps aside", "Sai do caminho"),
    ("Deja sitio a las ventanas", "Makes room for windows", "Dá espaço às janelas"),
    ("Siempre", "Always", "Sempre"),
    ("Encima de las ventanas", "On top of windows", "Por cima das janelas"),
    ("Lugar", "Place", "Lugar"),
    ("LUGAR", "PLACE", "LUGAR"),
    ("Según la barra", "Follow the taskbar", "Conforme a barra"),
    ("CUÁNDO SE VE", "WHEN IT SHOWS", "QUANDO APARECE"),
    ("QUÉ TRAE", "WHAT IT HAS", "O QUE TRAZ"),
    ("Isla dinámica", "Dynamic island", "Ilha dinâmica"),
    ("Isla", "Island", "Ilha"),
    ("Pausa", "Pause", "Pausa"),
    ("Una píldora con la hora que se abre al acercar el ratón", "A pill with the time that opens when the mouse gets close", "Uma pílula com a hora que abre ao aproximar o mouse"),
    ("Púlsalas para abrirla en esa página. Dentro, la rueda del ratón pasa de una a otra.", "Click one to open the island there. Inside, the mouse wheel moves between pages.", "Clique para abrir nessa página. Dentro, a roda do mouse passa de uma a outra."),
    ("Sobre la canción, la rueda cambia el volumen de ese programa. El clima se enciende al escribir tu ciudad.", "Over the song, the wheel changes that program's volume. Weather turns on when you type your city.", "Sobre a música, a roda muda o volume desse programa. O clima liga ao digitar sua cidade."),
    ("Elige cómo se ve, dónde va y si se esconde", "Choose how it looks, where it goes and whether it hides", "Escolha a aparência, o lugar e se ela se esconde"),
    ("Posición de la barra", "Taskbar position", "Posição da barra"),
    ("Tu versión de Windows no deja moverla.", "Your version of Windows does not let it move.", "Sua versão do Windows não permite movê-la."),
    ("Sonido y micrófono", "Sound and microphone", "Som e microfone"),
    ("Volumen de cada aplicación y quién te escucha", "Volume of each app and who is listening", "Volume de cada aplicativo e quem escuta você"),
    ("Micrófono junto al reloj", "Microphone next to the clock", "Microfone ao lado do relógio"),
    ("Verde si alguien te escucha, rojo en silencio. Con un clic se silencia para todos.", "Green if someone is listening, red when muted. One click mutes it for every app.", "Verde se alguém escuta, vermelho no mudo. Um clique silencia para todos."),
    ("Abrir micrófono", "Open microphone", "Abrir microfone"),
    ("De 2 en 2; rápido, de 4 en 4", "2 at a time; fast, 4 at a time", "De 2 em 2; rápido, de 4 em 4"),
    ("SI NO VES LOS ICONOS", "IF YOU DO NOT SEE THE ICONS", "SE VOCÊ NÃO VÊ OS ÍCONES"),
    ("Con este botón quedan siempre a la vista.", "This button keeps them always in sight.", "Com este botão ficam sempre à vista."),
    ("Dejarlos en la barra", "Keep on the taskbar", "Deixar na barra"),
    ("Sin cuenta ni rastreo. Internet, solo si enciendes el clima o el traductor.", "No account, no tracking. Internet only if you turn on weather or translator.", "Sem conta nem rastreamento. Internet, só se ligar o clima ou o tradutor."),
    ("Ctrl + Alt + Mayús y:   M Mirador  ·  V Mezclador  ·  P Perfil  ·  C Isla  ·  S Silenciar el micrófono", "Ctrl + Alt + Shift and:   M Dashboard  ·  V Mixer  ·  P Profile  ·  C Island  ·  S Mute the microphone", "Ctrl + Alt + Shift e:   M Painel  ·  V Mixer  ·  P Perfil  ·  C Ilha  ·  S Silenciar o microfone"),
    ("Silenciar el micrófono", "Mute the microphone", "Silenciar o microfone"),
    ("Micrófono", "Microphone", "Microfone"),
    ("LO ESTÁN USANDO", "IN USE BY", "EM USO POR"),
    ("Ninguna aplicación está usando el micrófono", "No app is using the microphone", "Nenhum aplicativo está usando o microfone"),
    ("Lo usa {a}", "Used by {a}", "Em uso por {a}"),
    ("Lo usan {a} y {b}", "Used by {a} and {b}", "Em uso por {a} e {b}"),
    ("Lo usan {a} y {n} más", "Used by {a} and {n} more", "Em uso por {a} e mais {n}"),
    ("Nadie lo está usando", "Nobody is using it", "Ninguém está usando"),
    ("No hay micrófono", "No microphone", "Sem microfone"),
    ("Silenciado: nadie te oye", "Muted: nobody hears you", "Mudo: ninguém ouve você"),
    ("Silenciado", "Muted", "Mudo"),
    ("Micrófono abierto", "Microphone on", "Microfone aberto"),
    ("Micrófono silenciado", "Microphone muted", "Microfone mudo"),
    ("Ninguna aplicación te oye", "No app can hear you", "Nenhum aplicativo ouve você"),
    ("Las aplicaciones vuelven a oírte", "Apps can hear you again", "Os aplicativos voltam a ouvir você"),
    ("Silenciar todo", "Mute all", "Silenciar tudo"),
    ("Cuando una aplicación lo abra, la verás aquí", "When an app opens it, you will see it here", "Quando um aplicativo abrir, aparecerá aqui"),
    ("Conecta uno y aparecerá aquí", "Plug one in and it will show here", "Conecte um e ele aparecerá aqui"),
    ("Controles", "Controls", "Controles"),
    ("Calendario", "Calendar", "Calendário"),
    ("Clima", "Weather", "Clima"),
    ("Temporizador", "Timer", "Timer"),
    ("Recordatorios", "Reminders", "Lembretes"),
    ("Recordatorio", "Reminder", "Lembrete"),
    ("Equipo", "Computer", "Computador"),
    ("Estante", "Shelf", "Estante"),
    ("Portapapeles", "Clipboard", "Área de transf."),
    ("Vaciar", "Clear", "Limpar"),
    ("Copiar", "Copy", "Copiar"),
    ("Traductor", "Translator", "Tradutor"),
    ("Dejar abierta", "Keep open", "Manter aberta"),
    ("Soltar", "Unpin", "Soltar"),
    ("{n} de {m} guardados", "{n} of {m} saved", "{n} de {m} salvos"),
    ("{n} de {m}. Se borra al salir", "{n} of {m}. Cleared on exit", "{n} de {m}. Apaga ao sair"),
    ("Archivos y capturas a mano", "Files and screenshots at hand", "Arquivos e capturas à mão"),
    ("Cópialos en cualquier sitio y pulsa Pegar", "Copy them anywhere and click Paste", "Copie-os em qualquer lugar e clique em Colar"),
    ("Guarda lo que copias", "Keep what you copy", "Guarde o que você copia"),
    ("Copia un texto y pulsa Guardar. Solo queda en memoria", "Copy some text and click Save. Kept in memory only", "Copie um texto e clique em Salvar. Fica só na memória"),
    ("Archivos guardados", "Files saved", "Arquivos salvos"),
    ("Captura guardada", "Screenshot saved", "Captura salva"),
    ("Guardando la captura…", "Saving the image…", "Salvando a captura…"),
    ("No se pudo guardar la captura", "Could not save the image", "Não foi possível salvar"),
    ("No hay archivos ni capturas", "No files or images copied", "Nada copiado para colar"),
    ("No se pudo abrir: ¿sigue ahí?", "Could not open: moved?", "Não abriu: ainda está lá?"),
    ("No hay texto copiado", "No text copied", "Não há texto copiado"),
    ("Ese texto es demasiado largo", "That text is too long", "Esse texto é longo demais"),
    ("Copiado", "Copied", "Copiado"),
    ("No se pudo copiar", "Could not copy", "Não foi possível copiar"),
    ("No cabe entero: se recortó", "Too long: it was trimmed", "Não cabe inteiro: foi cortado"),
    ("Viene apagado. Lo que escribas o pegues aquí se envía a", "Off by default. What you type or paste here is sent to", "Vem desligado. O que você digitar ou colar é enviado ao"),
    ("MyMemory, un servicio gratuito y sin cuenta que guarda", "MyMemory, a free service with no account that keeps", "MyMemory, um serviço grátis e sem conta que guarda"),
    ("los textos que recibe.", "the texts it receives.", "os textos que recebe."),
    ("No escribas contraseñas ni datos privados.", "Do not type passwords or private data.", "Não digite senhas nem dados privados."),
    ("Encender traductor", "Turn on translator", "Ligar tradutor"),
    ("Apagar", "Turn off", "Desligar"),
    ("Escribe o pega un texto", "Type or paste some text", "Digite ou cole um texto"),
    ("La traducción aparece mientras escribes", "The translation appears as you type", "A tradução aparece enquanto você digita"),
    ("Se entendió", "Understood as", "Entendido como"),
    ("MyMemory, en línea", "MyMemory, online", "MyMemory, on-line"),
    ("Sin conexión para traducir", "No connection to translate", "Sem conexão para traduzir"),
    ("Se acabó el cupo gratuito de hoy", "Today's free quota is used up", "A cota grátis de hoje acabou"),
    ("El texto ya está en ese idioma", "The text is already in that language", "O texto já está nesse idioma"),
    ("El servicio no pudo traducirlo", "The service could not translate it", "O serviço não conseguiu traduzir"),
    ("Guardar", "Save", "Salvar"),
    ("Traducir", "Translate", "Traduzir"),
    ("Pegar", "Paste", "Colar"),
    ("Limpiar", "Clear", "Limpar"),
    ("Intercambiar idiomas", "Swap languages", "Trocar idiomas"),
    ("Idioma de origen", "Source language", "Idioma de origem"),
    ("Idioma de destino", "Target language", "Idioma de destino"),
    ("Copiar traducción", "Copy translation", "Copiar tradução"),
    ("Traduciendo…", "Translating…", "Traduzindo…"),
    ("Detectar", "Detect", "Detectar"),
    ("No hay nada sonando", "Nothing is playing", "Nada está tocando"),
    ("Pon música o un video y lo controlas aquí", "Play music or a video and control it here", "Toque uma música ou vídeo e controle aqui"),
    ("Reproducir o pausar", "Play or pause", "Reproduzir ou pausar"),
    ("Canción anterior", "Previous song", "Música anterior"),
    ("Canción siguiente", "Next song", "Próxima música"),
    ("Avanzar en la canción", "Seek in the song", "Avançar na música"),
    ("Hoy", "Today", "Hoje"),
    ("Mañana", "Tomorrow", "Amanhã"),
    ("Día anterior", "Previous day", "Dia anterior"),
    ("Día siguiente", "Next day", "Próximo dia"),
    ("Mes anterior", "Previous month", "Mês anterior"),
    ("Mes siguiente", "Next month", "Próximo mês"),
    ("Más temprano", "Earlier", "Mais cedo"),
    ("Más tarde", "Later", "Mais tarde"),
    ("Menos minutos", "Fewer minutes", "Menos minutos"),
    ("Más minutos", "More minutes", "Mais minutos"),
    ("Empezar", "Start", "Iniciar"),
    ("Pausar", "Pause", "Pausar"),
    ("Seguir", "Resume", "Continuar"),
    ("Volver al primero", "Back to the first", "Voltar ao primeiro"),
    ("Ver más", "See more", "Ver mais"),
    ("Ver {n} más", "See {n} more", "Ver mais {n}"),
    ("Añadir", "Add", "Adicionar"),
    ("¿Qué quieres recordar?", "What should Ascua remind you of?", "O que você quer lembrar?"),
    ("Escribe algo, elige cuándo y Ascua te avisa a esa hora.", "Type something, pick a time and Ascua will remind you.", "Escreva algo, escolha quando e o Ascua avisa na hora."),
    ("Escribe primero qué quieres recordar.", "First type what to remember.", "Primeiro escreva o que quer lembrar."),
    ("Esa hora ya pasó: elige una más tarde.", "That time has passed: pick a later one.", "Essa hora já passou: escolha outra."),
    ("La lista está llena: quita alguno.", "The list is full: remove one.", "A lista está cheia: remova um."),
    ("No se pudo guardar en el disco.", "Could not save to disk.", "Não foi possível salvar no disco."),
    ("Se acabó el tiempo", "Time is up", "O tempo acabou"),
    ("Han pasado {n} min", "{n} min have passed", "Passaram {n} min"),
    ("¿En qué ciudad estás?", "Which city are you in?", "Em que cidade você está?"),
    ("Escribe tu ciudad", "Type your city", "Digite sua cidade"),
    ("Buscar", "Search", "Buscar"),
    ("Buscando…", "Searching…", "Buscando…"),
    ("Cambiar ciudad", "Change city", "Trocar cidade"),
    ("Consultando el tiempo…", "Checking the weather…", "Consultando o clima…"),
    ("No conozco esa ciudad. Prueba con otra cercana.", "I do not know that city. Try one nearby.", "Não conheço essa cidade. Tente outra próxima."),
    ("No hay conexión a internet", "No internet connection", "Sem conexão com a internet"),
    ("Sin conexión: se intentará de nuevo", "Offline: it will try again", "Sem conexão: vai tentar de novo"),
    ("Viene apagado. Al buscar, Ascua envía el nombre de la ciudad a", "Off by default. When you search, Ascua sends the city name to", "Vem desligado. Ao buscar, o Ascua envia o nome da cidade ao"),
    ("Open-Meteo y luego pide el tiempo cada media hora. Nada más.", "Open-Meteo, then asks for the weather every half hour. That is all.", "Open-Meteo e depois pede o clima a cada meia hora. Nada mais."),
    ("Datos del tiempo: Open-Meteo.com", "Weather data: Open-Meteo.com", "Dados do clima: Open-Meteo.com"),
    ("Despejado", "Clear", "Céu limpo"),
    ("Algo nublado", "Partly cloudy", "Parcialmente nublado"),
    ("Nublado", "Cloudy", "Nublado"),
    ("Niebla", "Fog", "Neblina"),
    ("Llovizna", "Drizzle", "Garoa"),
    ("Lluvia", "Rain", "Chuva"),
    ("Nieve", "Snow", "Neve"),
    ("Tormenta", "Storm", "Tempestade"),
    ("Tiempo", "Weather", "Clima"),
    ("Sensación", "Feels like", "Sensação"),
    ("Humedad", "Humidity", "Umidade"),
    ("Viento", "Wind", "Vento"),
    ("Máx.", "High", "Máx."),
    ("Mín.", "Low", "Mín."),
    ("Temperatura", "Temperature", "Temperatura"),
    ("Gráfica", "Graphics", "Gráfica"),
    ("Leyendo el equipo…", "Reading the computer…", "Lendo o computador…"),
    ("Sin dato", "No data", "Sem dado"),
    ("Listo", "Done", "Pronto"),
    ("Quitar la ciudad", "Remove the city", "Remover a cidade"),
    ("Clic: gestionar\nClic central: silenciar", "Click: manage\nMiddle click: mute", "Clique: gerenciar\nClique do meio: silenciar"),
];

/// Lo que se acaba de dibujar en este hilo: todo texto fijo tiene traduccion, ninguno sale recortado, ni se sale de la
/// ventana o de su control, y ninguno pisa a otro. Devuelve los fallos.
#[cfg(test)]
pub fn revisar(que: &str, ancho: f64, zonas: &[(f64, f64, f64, f64)]) -> std::collections::BTreeSet<String> {
    let mut mal = std::collections::BTreeSet::new();
    let ajeno = |s: &str| s.starts_with("C:\\") || s.ends_with(" °C") || ["ascua", "Ascua", "CPU", "RAM", "GPU", "Español", "English", "Português"].contains(&s) || !s.chars().any(|c| c.is_alphabetic());
    // De los textos con datos basta su trozo fijo mas largo.
    let trozo = |s: &'static str| s.split(['{', '}']).max_by_key(|p| p.len()).unwrap().trim();
    let hechos: Vec<&str> = TEXTOS.iter().flat_map(|f| [f.0, f.1, f.2]).map(trozo).filter(|s| s.len() > 3).collect();
    for s in VISTOS.take() {
        if s.contains('…') {
            mal.insert(format!("{que}: recortado: {s}"));
        } else if !TEXTOS.iter().any(|f| f.0 == s) && !hechos.iter().any(|h| s.contains(h)) && !ajeno(&s) {
            mal.insert(format!("{que}: sin traducir: {s}"));
        }
    }
    let cajas = CAJAS.take();
    for (i, (x0, y0, x1, y1, s)) in cajas.iter().enumerate() {
        if *x0 < 0.0 || *x1 > ancho - 8.0 {
            mal.insert(format!("{que}: se sale: {s} {x0:.0}..{x1:.0}"));
        }
        if let Some(z) = zonas.iter().find(|z| *x0 >= z.0 && *x0 < z.0 + z.2 && *y0 >= z.1 && *y1 <= z.1 + z.3) {
            // Los botones pequenos de seccion llevan el nombre debajo del icono, sin margen propio.
            if *x1 > z.0 + z.2 - if z.2 < 60.0 { -0.5 } else { 4.0 } {
                mal.insert(format!("{que}: no cabe en su control: {s} {x1:.0} de {:.0}", z.0 + z.2));
            }
        }
        for (a0, b0, a1, b1, o) in &cajas[i + 1..] {
            if s != o && x1 > a0 && a1 > x0 && *y1 - 4.0 > *b0 && *b1 - 4.0 > *y0 {
                mal.insert(format!("{que}: {s} pisa a {o}"));
            }
        }
    }
    mal
}

/// Las demas pruebas corren a la vez y tambien crean objetos graficos: se espera a que suelten los suyos. Una fuga de
/// verdad no baja nunca y agota la espera.
#[cfg(test)]
pub fn baja_de(objetos: impl Fn() -> u32, tope: u32) -> bool {
    (0..200).any(|_| {
        if objetos() < tope {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
        false
    })
}

/// Lo que hay detras de las ventanas en las imagenes de prueba: un trozo de `ASCUA_FONDO` (1920 x 1080 en crudo, 4 bytes
/// por pixel) o cuadros de colores fuertes, el caso dificil para leer.
#[cfg(test)]
pub fn detras(an: i32, al: i32, x: i32, y: i32) -> Vec<u32> {
    match std::env::var("ASCUA_FONDO").ok().and_then(|r| std::fs::read(r).ok()) {
        Some(b) => (0..an * al).map(|i| {
            let k = (((y + i / an).clamp(0, 1079) * 1920 + (x + i % an).clamp(0, 1919)) * 4) as usize;
            u32::from_le_bytes([b[k], b[k + 1], b[k + 2], 0])
        }).collect(),
        None => (0..an * al).map(|i| if (i % an) / 160 % 2 == (i / an) / 160 % 2 { 0x2A6FD0 } else { 0xF0E6D2 }).collect(),
    }
}

/// Idioma de las imagenes de prueba: `ASCUA_IDIOMA=en`.
#[cfg(test)]
pub fn de_entorno() {
    let v = std::env::var("ASCUA_IDIOMA").unwrap_or_default();
    elegir(CLAVES.iter().position(|k| *k == v).filter(|i| *i > 0).unwrap_or(1) as u8);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_tabla_esta_completa_y_sin_repetidos() {
        for (i, f) in TEXTOS.iter().enumerate() {
            assert!(!f.1.is_empty() && !f.2.is_empty(), "{}", f.0);
            assert!(TEXTOS[..i].iter().all(|g| g.0 != f.0), "repetido: {}", f.0);
            for dato in ["{n}", "{v}", "{a}", "{b}", "{d}", "{h}"] {
                assert_eq!([f.1.contains(dato), f.2.contains(dato)], [f.0.contains(dato); 2], "{} pierde {dato}", f.0);
            }
        }
    }

    /// Tambien los que solo salen al fallar algo, que las imagenes de prueba no ensenan.
    #[test]
    fn los_textos_de_la_isla_estan_en_la_tabla() {
        let mut falta = Vec::new();
        for codigo in [include_str!("isla.rs"), include_str!("microfono.rs"), include_str!("clima.rs"), include_str!("mezclador.rs")] {
            let codigo = codigo.split("#[cfg(test)]\nmod pruebas").next().unwrap();
            for l in codigo.lines().filter(|l| !l.trim_start().starts_with("//")) {
                for s in l.split('"').skip(1).step_by(2) {
                    let frase = s.chars().next().map_or(false, |c| c.is_uppercase() || c == '¿') && s.chars().nth(1).map_or(false, |c| c.is_lowercase() || c == 'Q' || c == 'E');
                    let ajeno = s.contains("Ascua -") || s.starts_with("Ascua: {") || s.starts_with("Ascua/") || ["Ascua", "GET", "Accept", "Windows.", "Local", "DE"].iter().any(|p| s == *p || p.ends_with('.') && s.starts_with(p));
                    if frase && !ajeno && !TEXTOS.iter().any(|f| f.0 == s) {
                        falta.push(s);
                    }
                }
            }
        }
        assert!(falta.is_empty(), "sin traducir: {falta:#?}");
    }

    #[test]
    fn cada_idioma_escribe_lo_suyo() {
        assert_eq!([0x080A, 0x0C0A, 0x0416, 0x0816, 0x0409, 0x0411].map(de_windows), [ES, ES, PT, PT, EN, EN]);
        let doc = "\u{feff}uno\n=====[ English ]=====\n\ndos\r\n=====[ x ]=====\ntres\n";
        for (i, texto, numero, parte) in [(ES, "Sonido", "1,5 %", "uno"), (EN, "Sound", "1.5%", "dos"), (PT, "Som", "1,5%", "tres")] {
            elegir(i);
            assert_eq!((t("Sonido"), cifra("1.5 %".into()).as_str(), seccion(doc).as_str(), t("Discord")), (texto, numero, parte, "Discord"));
        }
    }
}
