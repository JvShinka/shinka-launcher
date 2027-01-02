//! Portuguese text for the settings the project's own pt-BR locale does not cover.
//! Columns: key, label, explanation, group. An empty label uses the locale file.
use super::catalog::Topic;
use std::{collections::HashMap, sync::LazyLock};

pub struct Entry {
    pub key: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    pub group: &'static str,
}

const fn e(key: &'static str, label: &'static str, about: &'static str, group: &'static str) -> Entry {
    Entry { key, label, about, group }
}

/// Groups of the Gráficos page, with the category that shows them.
const BA: &str = "Ponto de partida";
const UP: &str = "Resolução e nitidez";
const RR: &str = "Ray Reconstruction";
const FG: &str = "Geração de quadros";
const LA: &str = "Atraso dos comandos";
const GA: &str = "Escala e suavização do jogo";
const RT: &str = "Sombras, água e névoa";
const RY: &str = "Ray tracing";
const RL: &str = "Luz e reflexos com ray tracing";
const RS: &str = "Sombras com ray tracing";
const TX: &str = "Texturas e memória de vídeo";
const DT: &str = "Detalhe e distância";
const IM: &str = "Imagem e efeitos";
const SC: &str = "Tela e janela";
const FR: &str = "Ritmo de quadros";
const HD: &str = "HDR";
const KB: &str = "Teclado, mouse e câmera";
const DS: &str = "DualSense";
const HU: &str = "Painel de desempenho";
const ME: &str = "Menus e avisos";
const NR: &str = "DLSS 5, em teste";
const EX: &str = "Efeitos em teste";
const FX: &str = "Correções do jogo";
const ST: &str = "Ao iniciar o jogo";
const SH: &str = "Shaders e memória";
const SM: &str = "SM86, programa extra";
const UD: &str = "Atualizações";

pub static ENTRIES: &[Entry] = &[
    e("profile", "Predefinição gráfica", "Equilíbrio entre imagem e velocidade. Depois de escolher, ajuste as opções abaixo como quiser.", BA),
    e("upscaler", "Upscaler", "Quem completa a imagem. O jogo é desenhado menor e ampliado até a sua tela, para ganhar quadros. Em placa RTX, o melhor é o DLSS.", UP),
    e("upscaler_mode", "Qualidade do upscaling", "Tamanho em que o jogo é desenhado antes de ampliar. Maior fica mais nítido; menor dá mais quadros. Nativo com DLSS é o DLAA.", UP),
    e("dlss_preset", "Versão da IA do DLSS", "Cada letra é uma IA da NVIDIA treinada de um jeito. Na dúvida, deixe em Padrão.", UP),
    e("ray_reconstruction", "Ray Reconstruction", "A IA da NVIDIA limpa o chuvisco de reflexos e luzes com ray tracing. A imagem fica mais limpa e a placa trabalha mais.", RR),
    e("rr_mode", "Qualidade do Ray Reconstruction", "Tamanho em que o jogo é desenhado enquanto o Ray Reconstruction está ligado.", RR),
    e("fg_backend", "Quem cria os quadros", "O método que cria os quadros extras. Só importa com Quadros criados ligado. Muda ao reiniciar o jogo.", FG),
    e("fg_multiplier", "Quadros criados", "Põe quadros feitos por IA entre os reais. O jogo parece mais fluido, mas não responde mais rápido.", FG),
    e("fg_camera", "Leitura da câmera", "Ajuste fino da geração de quadros. Deixe em Real, que usa o movimento verdadeiro da câmera.", FG),
    e("latency_mode", "NVIDIA Reflex", "Diminui o tempo entre o seu comando e a resposta na tela.", LA),
    e("sharpening", "Nitidez", "Reforça os contornos depois do upscaling. Muito alto deixa a imagem áspera.", UP),
    e("sharpen_mode", "Filtro de nitidez", "Quem aplica a opção Nitidez. Com Nitidez em 0, não muda nada.", UP),
    e("scaling_mode", "Tamanho interno da imagem", "Desenha o jogo menor e amplia. Só vale com o Upscaler desligado; com DLSS, quem manda é a Qualidade do upscaling.", GA),
    e("taa", "Suavização própria do jogo (TAA)", "Alisa as bordas usando os quadros anteriores. 0 desliga e 1 é o original.", GA),
    e("rt_ultra", "Qualidade do ray tracing", "Aumenta a qualidade dos efeitos de ray tracing em troca de mais trabalho da placa.", RY),
    e("directional_shadow_quality", "Sombras do sol", "Definição das sombras que o sol faz em prédios, árvores e pessoas. Maior deixa as bordas mais limpas e pesa mais.", RT),
    e("sun_shadow_sharpness", "Borda da sombra do sol", "Nitidez da borda das sombras do sol, em porcentagem. 100 é o original; valores maiores deixam sombras distantes mais definidas.", RT),
    e("local_shadow_quality", "Sombras de postes e faróis", "Definição das sombras feitas por postes, faróis e lâmpadas.", RT),
    e("soft_shadows", "Sombras suaves", "Deixa a borda da sombra mais macia conforme ela se afasta do objeto.", RT),
    e("reflection_quality", "Reflexos", "Reflexos em vidros, carros e piso molhado. Maior fica mais nítido e pesa mais.", RL),
    e("volumetrics_quality", "Névoa e raios de luz", "Névoa, fumaça no ar e os raios de sol que passam por ela.", RT),
    e("water_quality", "Água", "Qualidade geral do mar, das piscinas e das poças.", RT),
    e("hair_tile_shadows", "Sombras do cabelo", "O cabelo faz sombra nele mesmo e no rosto.", RT),
    e("texture_detail", "Tamanho das texturas", "Completo usa a textura original. Os outros níveis liberam memória da placa e deixam a imagem menos nítida.", TX),
    e("texture_bias", "Ajuste de nível das texturas", "Compensa a escala do upscaling para manter as texturas nítidas. Automático ajusta sozinho; 0 usa o valor do jogo.", TX),
    e("aniso_16", "Filtro anisotrópico 16×", "Mantém nítidas as superfícies vistas de lado, como ruas e calçadas.", TX),
    e("card_budget", "Orçamento de memória de vídeo", "Memória de vídeo que o jogo pode usar, em MB. 0 deixa automático.", TX),
    e("stream_budget", "Orçamento de streaming", "Memória reservada para carregar texturas, em MB. 0 deixa automático.", SH),
    e("view_distance", "Distância de visão", "Até onde o cenário continua aparecendo. Maior mostra mais longe e pesa mais no processador e na placa.", DT),
    e("lod_scale", "Distância do detalhe", "Até onde os objetos usam o modelo detalhado, em vez do simples. Maior alcança mais longe e pesa mais.", DT),
    e("tree_tessellation", "Tesselação das árvores", "Dá mais volume a troncos e galhos. Pesa muito na placa, por isso vem desligado.", DT),
    e("motion_blur", "", "Suaviza movimentos rápidos. Desligado dá uma visão mais clara ao virar a câmera.", IM),
    e("motion_blur_scale", "Força do desfoque", "Só vale com o Desfoque de movimento ligado. 1× é o original.", IM),
    e("motion_blur_limit", "Tamanho máximo do desfoque", "Só vale com o Desfoque de movimento ligado. 16 é o original.", IM),
    e("depth_of_field", "Profundidade de campo", "Desfoca o que está fora do foco da câmera.", IM),
    e("vignette", "Vinheta da tela", "Escurece levemente os cantos da imagem.", IM),
    e("aim_vignette", "Vinheta ao mirar", "Escurece os cantos enquanto você mira.", IM),
    e("heatwave", "Ondas de calor", "Distorção do ar quente sobre o asfalto e o fogo.", IM),
    e("gamma", "Gama", "Clareia ou escurece os tons médios da imagem. 15 é o original.", IM),
    e("resolution", "", "Largura e altura da imagem em pixels. Seguir o monitor dá a imagem mais nítida.", SC),
    e("window_mode", "Modo de janela", "Como a janela do jogo ocupa a tela.", SC),
    e("monitor", "Monitor", "Tela onde o jogo abre.", ST),
    e("frame_pacing", "Ritmo de quadros", "Manual usa o limite escolhido. VRR automático calcula um limite para monitores com taxa variável.", FR),
    e("frame_rate", "", "Limita os quadros por segundo para reduzir calor e consumo. 0 deixa sem limite.", FR),
    e("vsync", "VSync", "Sincroniza os quadros com o monitor para reduzir cortes na imagem.", FR),
    e("no_tearing", "Impedir cortes na imagem", "Desliga a apresentação com cortes mesmo quando o sistema permite. Deixe desligado se usa taxa variável (VRR).", FR),
    e("sync_interval", "Espera entre quadros", "Quantas atualizações do monitor cada quadro espera. Só vale com o limite de quadros em 0.", FR),
    e("background_fps", "FPS em segundo plano", "Limite de quadros quando o jogo não está em foco.", FR),
    e("hdr", "Saída HDR", "Usa mais cores e brilho em uma tela com HDR ligado no Windows.", HD),
    e("hdr_auto", "Detectar HDR", "Liga o HDR quando a tela e o Windows estão com HDR ativo.", HD),
    e("hdr_tonemap", "Mapeamento de tons", "Curva usada para adaptar o brilho da cena à tela HDR.", HD),
    e("hdr_peak_nits", "Pico de brilho", "Brilho máximo da tela, em nits. 0 usa o valor informado pelo monitor.", HD),
    e("hdr_paper_white", "Branco de referência", "Brilho da interface e do painel em HDR, em nits.", HD),
    e("hdr_brightness", "Brilho do HDR", "Multiplica o brilho da imagem em HDR.", HD),
    e("kbm_enabled", "Teclado e mouse", "Permite jogar com teclado e mouse.", KB),
    e("keyboard_driving", "Direção pelo teclado", "W e S controlam acelerador e freio em carros, barcos e motos.", KB),
    e("mixed_input", "Entrada combinada", "Usa controle e teclado ou mouse ao mesmo tempo, sem trocar de modo.", KB),
    e("prompts", "Ícones dos botões", "Quais botões aparecem nas dicas. Automático segue o último dispositivo usado.", KB),
    e("preset", "Esquema de teclado e mouse", "Ponto de partida para os comandos de teclado e mouse. Trocar o esquema substitui os atalhos atuais.", KB),
    e("first_person", "Primeira pessoa", "Mostra o jogo pelos olhos do personagem, a pé e dirigindo. F7 também alterna.", KB),
    e("pad_first_person", "Atalho de primeira pessoa", "Combinação do controle que alterna a câmera em primeira pessoa.", KB),
    e("ds_haptics", "Resposta tátil", "Sente movimentos e impactos pela vibração do DualSense.", DS),
    e("ds_ps5_feel", "Sensação de PS5", "Usa os ajustes de vibração do PS5 apenas em controles DualSense. Automático não altera controles Xbox.", DS),
    e("ds_haptics_gain", "Intensidade tátil", "Ganho da resposta tátil, em decibéis.", DS),
    e("ds_triggers", "Gatilhos adaptáveis", "Liga a resistência dos gatilhos do DualSense.", DS),
    e("ds_trigger_strength", "Força dos gatilhos", "Força da resistência dos gatilhos.", DS),
    e("ds_trigger_rumble", "Vibração nos gatilhos", "Liga a vibração dos gatilhos.", DS),
    e("ds_speaker", "Alto-falante do controle", "Toca sons pelo alto-falante do DualSense.", DS),
    e("ds_speaker_gain", "Volume do alto-falante", "Ganho do alto-falante, em decibéis.", DS),
    e("ds_police_radio", "Rádio da polícia no controle", "Toca o rádio da polícia pelo alto-falante do controle.", DS),
    e("ds_lightbar", "Barra de luz", "Permite que o jogo controle a luz do DualSense.", DS),
    e("ds_touchpad_map", "Mapa no touchpad", "Abre o mapa pelo touchpad do DualSense.", DS),
    e("perf_overlay", "Painel de desempenho", "Mostra FPS e detalhes durante o jogo.", HU),
    e("perf_overlay_style", "Estilo do monitor de FPS", "Aparência do monitor de FPS.", HU),
    e("panel_corner", "Posição do painel", "Canto da tela onde o painel de desempenho aparece.", HU),
    e("hud_specs", "Peças do PC no painel", "Mostra o processador e a placa de vídeo no painel de desempenho.", HU),
    e("overlay_style", "Estilo do menu F10", "Clássico traz de volta o menu F10 antigo, com todos os parâmetros. Moderno é o menu novo.", ME),
    e("shader_toast", "Aviso de shaders", "Mostra um aviso enquanto o jogo prepara shaders.", ME),
    e("reduce_motion", "Reduzir animações", "Diminui as animações dos menus dentro do jogo.", ME),
    e("boot_hint", "Dica ao iniciar", "Mostra o atalho do menu quando o jogo abre.", ME),
    e("pad_chord", "Abrir o menu pelo controle", "Permite abrir o menu do F10 com uma combinação no controle.", ME),
    e("enabled", "Conquistas", "Registra conquistas durante o jogo.", ME),
    e("dlss_nr", "Ligar o DLSS 5", "Recurso novo da NVIDIA que refaz luz e materiais com IA. Aqui ainda é teste e pede arquivos e placa compatíveis.", NR),
    e("dlss_nr_intensity", "Força do efeito", "Quanto o DLSS 5 muda a imagem.", NR),
    e("dlss_nr_structure", "Força nas formas", "Quanto ele mexe nos contornos e nas formas.", NR),
    e("dlss_nr_tone", "Força nas cores", "Quanto ele mexe no tom e na luz.", NR),
    e("dlss_nr_skin", "Força na pele", "Quanto ele mexe na pele dos personagens.", NR),
    e("dlss_nr_build", "Formato da IA", "Automático escolhe o formato certo para a placa. Não precisa mexer.", NR),
    e("rt_gi_ultra", "Luz indireta ultra", "Sombras e interiores mais realistas. Pesa mais na placa e na memória de vídeo. Só vale no motor normal.", RY),
    e("path_tracing", "Path tracing", "Toda a luz calculada por raios. Lite faz a luz indireta; Completo soma mais rebotes e sombras do sol. Precisa de Ray Reconstruction, pesa muito e ainda está em teste.", RY),
    e("frame_warp_with_fg", "Frame Warp com quadros criados", "Deixa usar o Frame Warp, uma opção do Reflex acima, junto com a geração de quadros. Em teste.", LA),
    e("mfg_unlocker", "Liberar 3× ou mais na RTX 40", "Só muda algo em placas RTX 40. As RTX 50 já têm isso de fábrica.", FG),
    e("first_person_fov", "Visão em primeira pessoa", "Quanto se enxerga para os lados, em graus. Padrão usa o do jogo.", EX),
    e("weather_fix", "Correção do clima", "Correção do projeto para os efeitos de clima.", FX),
    e("rain_fix", "Correção da chuva", "Correção do projeto para a chuva.", FX),
    e("water_disturber_order", "Ordem da perturbação da água", "Corrige a espuma e as ondas que piscam em piscinas e fontes.", FX),
    e("legacy_audio_clamp", "Áudio no modo antigo", "Deixe desligado. Se o som cortar ou estalar, ligue para voltar ao buffer de áudio original no próximo início.", FX),
    e("console", "Console de base", "Perfil que o jogo usa nas opções que você não alterou.", ST),
    e("movies", "Vídeos de abertura", "Desligado pula a abertura no próximo início. Os vídeos dentro do jogo continuam.", ST),
    e("low_memory", "Modo de memória", "Reduz o uso de RAM. Automático decide pela memória do PC.", SH),
    e("prewarm_tier", "Preparação de shaders", "Prepara shaders antes do jogo para reduzir engasgos. Inteligente prioriza os mais usados.", SH),
    e("compile_speed", "Núcleos para compilar", "Máximo usa todos os núcleos. Automático deixa o motor escolher.", SH),
    e("vram_limit", "Limite de memória de vídeo", "Limita o jogo a uma parte da memória da placa. Desligado usa o orçamento do Windows.", SH),
    e("shader_replace", "Substituição de shaders", "Usa os shaders substitutos da instalação, quando existirem.", SH),
    e("ui_half", "Resolução da interface do jogo", "Padrão segue o console escolhido; Desligado força a interface em resolução cheia.", SH),
    e("sm86_fg", "Usar o SM86", "Programa feito por terceiros que cria quadros no lugar do DLSS. Só funciona se você instalar o arquivo dele.", SM),
    e("sm86_fg_engine", "Método do SM86", "XeSS vai de 2× a 4×. DLSS vai de 2× a 6×.", SM),
    e("sm86_fg_hud", "Painel de teste do SM86", "Mostra números de atraso e ritmo do SM86 dentro do jogo.", SM),
    e("check_on_startup", "Procurar atualizações ao abrir", "O Shinka não usa esta opção. A dele fica em Instalação, no quadro Privacidade.", UD),
    e("channel", "Canal de atualização", "Estável recebe só versões finais; Experimental recebe prévias.", UD),
];

/// The game's own parameters, in the Avançado category. An empty label means nothing reads the value.
pub static RAW: &[Entry] = &[
    e("async_compute_enabled", "Fila paralela da placa", "Deixa a placa calcular luz e efeitos enquanto desenha o resto. Pode render mais quadros, e pode fazer luz e sombra piscarem. As predefinições do Shinka desligam.", "Trabalho da placa"),
    e("transfer_queues_enabled", "Fila separada para cópias", "Deixa a placa receber texturas e dados sem parar de desenhar. O efeito neste PC não foi medido.", "Trabalho da placa"),
    e("vrs_enabled", "Economia em áreas menos visíveis", "Desenha com menos precisão as partes da imagem que chamam menos atenção. Pode render quadros e pode borrar ou piscar. As predefinições do Shinka desligam.", "Trabalho da placa"),
    e("map_msaa", "Bordas lisas no mapa", "Suaviza o serrilhado das linhas do mapa.", "Trabalho da placa"),
    e("small_cull_threshold", "Esconder objetos pequenos", "Tamanho mínimo na tela para um objeto ser desenhado. 0 desenha todos.", "Trabalho da placa"),
    e("ambient_lighting_quality", "Luz ambiente", "A claridade geral que preenche as áreas sem sol direto.", RL),
    e("global_illumination_quality", "Luz rebatida", "A luz que bate no chão ou na parede e ilumina o que está em volta. É uma das partes que mais pesam na placa. Em Ultra, o motor pode voltar para Alto, porque a rua fica com uma névoa branca.", RL),
    e("lighting_quality", "Luzes da cena", "Como a luz de postes, faróis e lâmpadas aparece sobre as coisas.", "Luz e reflexos"),
    e("mirror_quality", "Espelhos", "Nitidez dos espelhos e retrovisores.", "Luz e reflexos"),
    e("ssro_sample_count", "Precisão dos reflexos rápidos", "Reflexos e cantos escuros feitos com o que já está na tela. Mais amostras deixam menos chuvisco.", "Luz e reflexos"),
    e("bvh_quality", "Precisão do ray tracing", "O quanto o cenário usado pelo ray tracing é fiel ao que você vê. Maior usa mais memória da placa.", RL),
    e("alpha_transmission", "Luz através de folhas e tecidos", "A luz que atravessa coisas finas, como folhas contra o sol. O motor pode recusar valores altos por segurança.", "Luz e reflexos"),
    e("subsurface_scatter_quality", "Luz na pele", "A luz que entra de leve na pele e deixa os rostos naturais.", "Pessoas e cabelo"),
    e("lens_flares_screen_res_div_exponent", "Redução do brilho de lente", "Cada passo corta pela metade a resolução do brilho que aparece ao olhar para uma luz forte. 0 deixa inteira.", "Luz e reflexos"),
    e("timecycle_quality", "Céu e cores do dia", "Qualidade das mudanças de luz e cor do amanhecer até a noite.", "Luz e reflexos"),
    e("rt_directional_shadows", "Sombras do sol", "Sombras do sol calculadas por raios. Prefira Baixo: acima disso o cabelo fica esbranquiçado e seu personagem pode ficar sem sombra. A nitidez vem da opção Sombras do sol em Luz e sombras.", RS),
    e("rt_local_shadows", "Sombras de postes e faróis", "Sombras de postes, faróis e lâmpadas calculadas por raios. Prefira Padrão: acima dele podem aparecer quadrados na imagem. O motor pode recusar valores altos.", RS),
    e("rt_lod_light_shadows", "Sombras de luzes distantes", "As luzes ao longe também fazem sombra.", RS),
    e("rt_dynamic_shadows", "Sombras do que se move", "Carros e pessoas em movimento entram nas sombras por raios.", RS),
    e("directional_screen_space_shadow_quality", "Sombras de contato", "Sombras pequenas onde os objetos encostam no chão, feitas com o que já está na tela. 0 desliga, 3 é o máximo.", "Sombras, ajuste fino"),
    e("shadow_alpha_shadow_quality", "Sombras de grades e folhas", "Sombras de coisas vazadas ou transparentes, como cercas e copas de árvores.", "Sombras, ajuste fino"),
    e("shadow_alpha_tinted_shadows", "Sombras coloridas", "Vidro colorido faz sombra da cor dele.", "Sombras, ajuste fino"),
    e("shadow_grass_shadows", "Sombras da grama", "A grama faz sombra no chão e nela mesma.", "Sombras, ajuste fino"),
    e("shadow_long_shadows", "Sombras longas", "Sombras compridas quando o sol está baixo.", "Sombras, ajuste fino"),
    e("shadow_particle_shadows", "Sombras da fumaça", "Fumaça, poeira e outras partículas fazem sombra.", "Sombras, ajuste fino"),
    e("world_height_shadow_quality", "Sombras do relevo distante", "Sombras de morros e construções grandes, ao longe.", "Sombras, ajuste fino"),
    e("tex_lod_scale_global", "Ajuste geral", "Vale para todas as texturas. Número maior mantém tudo nítido até mais longe e usa mais memória da placa.", "Distância em que as texturas ficam nítidas"),
    e("tex_lod_scale_buildings", "Prédios", "Até onde as fachadas continuam nítidas.", "Distância em que as texturas ficam nítidas"),
    e("tex_lod_scale_objects", "Objetos", "Até onde postes, placas, bancos e outros objetos continuam nítidos.", "Distância em que as texturas ficam nítidas"),
    e("tex_lod_scale_mat_high", "Materiais grandes", "Os materiais com as maiores texturas do jogo.", "Distância em que as texturas ficam nítidas"),
    e("tex_lod_scale_mat_med", "Materiais médios", "Os materiais com texturas de tamanho médio.", "Distância em que as texturas ficam nítidas"),
    e("tex_lod_scale_mat_low", "Materiais pequenos", "Os materiais com as menores texturas.", "Distância em que as texturas ficam nítidas"),
    e("tex_lod_scale_hd", "Modelos completos", "Os modelos na versão detalhada, usada de perto.", "Distância em que as texturas ficam nítidas"),
    e("tex_lod_scale_orphan_hd", "Modelos sem versão simples", "Os modelos que só existem na versão detalhada.", "Distância em que as texturas ficam nítidas"),
    e("tex_lod_scale_lod", "Meia distância", "Os modelos simplificados que aparecem depois dos completos.", "Distância em que as texturas ficam nítidas"),
    e("tex_lod_scale_slod1", "Longe", "O primeiro nível dos modelos distantes.", "Distância em que as texturas ficam nítidas"),
    e("tex_lod_scale_slod2", "Mais longe", "O segundo nível dos modelos distantes.", "Distância em que as texturas ficam nítidas"),
    e("tex_lod_scale_slod3", "Muito longe", "O terceiro nível dos modelos distantes.", "Distância em que as texturas ficam nítidas"),
    e("tex_lod_scale_slod4", "Horizonte", "O último nível: o que aparece no fundo da paisagem.", "Distância em que as texturas ficam nítidas"),
    e("texture_streaming_quality", "Carregamento de texturas", "Qualidade das texturas que o jogo busca enquanto você anda.", "Limite das texturas"),
    e("max_tex_upgrades_per_frame", "Texturas melhoradas por quadro", "Quantas texturas podem ficar mais nítidas a cada quadro. Maior tira o borrado mais rápido, com mais trabalho por quadro.", "Limite das texturas"),
    e("ped_max_texture_quality", "Pessoas", "A textura mais nítida que rostos, corpos e roupas podem usar.", "Limite das texturas"),
    e("ped_prop_max_texture_quality", "Acessórios das pessoas", "A textura mais nítida para óculos, chapéus, bolsas e outros acessórios.", "Limite das texturas"),
    e("vehicle_max_texture_quality", "Veículos", "A textura mais nítida que os veículos podem usar.", "Limite das texturas"),
    e("weapon_max_texture_quality", "Armas", "A textura mais nítida que as armas podem usar.", "Limite das texturas"),
    e("decoration_resolution_shift", "Redução nos enfeites", "Cada passo corta pela metade a textura de pequenos enfeites. 0 deixa inteira.", "Limite das texturas"),
    e("manual_mip_bias", "Nitidez forçada", "Número negativo deixa as texturas mais nítidas e pode fazer tremular. Positivo borra. 0 é o original.", "Limite das texturas"),
    e("hair_gpu_memory_budget", "Memória para cabelos", "Quanto da memória da placa os fios de cabelo podem usar.", "Pessoas e cabelo"),
    e("hair_simulation_quality", "Movimento do cabelo", "Como o cabelo balança com o vento e os movimentos.", "Pessoas e cabelo"),
    e("fur_display_quality", "Pelos", "Qualidade dos pelos de animais e de roupas felpudas.", "Pessoas e cabelo"),
    e("vehicle_hd_count", "Carros no máximo detalhe", "Quantos veículos podem usar o modelo completo ao mesmo tempo.", "Veículos"),
    e("vehicle_lod_bias", "Distância do detalhe dos carros", "Muda quando um carro troca para o modelo simples. 0 é o original.", "Veículos"),
    e("damage_models_enabled", "Amassados e danos", "Carros e objetos amassam e quebram com as batidas.", "Veículos"),
    e("tree_quality", "Árvores", "Qualidade de troncos, galhos e folhas. O motor pode recusar valores altos por segurança.", "Natureza"),
    e("imposter_quality", "Árvores e objetos muito distantes", "Qualidade das imagens planas que ficam no lugar do que está muito longe. O motor pode recusar valores altos por segurança.", "Natureza"),
    e("grass_lod", "Distância da grama", "Até onde a grama aparece com detalhe.", "Natureza"),
    e("deepsurface_quality", "Areia, lama e neve", "Superfícies que afundam e guardam marcas de passos e pneus.", "Natureza"),
    e("tessellation", "Relevo real", "Cria relevo de verdade em chão, pedras e troncos. Pesa na placa.", "Superfícies e objetos"),
    e("pom_quality", "Relevo simulado", "Faz tijolos e frestas parecerem fundos sem mudar o modelo. Mais leve que o Relevo real.", "Superfícies e objetos"),
    e("decal_quality", "Marcas e sujeira", "Marcas de pneu, buracos de bala, pichações e manchas.", "Superfícies e objetos"),
    e("particle_quality", "Fumaça, fogo e faíscas", "Quantidade e qualidade das partículas.", "Superfícies e objetos"),
    e("particle_lighting_quality", "Luz sobre a fumaça", "Como a luz aparece em fumaça, poeira e faíscas.", "Superfícies e objetos"),
    e("volumetrics_lighting_quality", "Luz na névoa", "Como o sol e os faróis aparecem dentro da névoa.", "Névoa e raios de luz"),
    e("volumetrics_raymarch_quality", "Precisão da névoa", "Quantos pontos da névoa são calculados. Mais pontos deixam os raios de luz mais lisos.", "Névoa e raios de luz"),
    e("volumetrics_raymarch_resolution_unclamped", "Névoa em resolução cheia", "Calcula a névoa no tamanho da imagem, em vez de um menor. Pesa mais na placa.", "Névoa e raios de luz"),
    e("water_simulation_quality", "Movimento da água", "Como a água reage a barcos, pessoas e objetos.", "Água"),
    e("water_surface_wave_sim_quality", "Ondas", "Qualidade das ondas na superfície.", "Água"),
    e("water_tessellation_quality", "Relevo das ondas", "O quanto a superfície da água sobe e desce de verdade.", "Água"),
    e("water_lighting_quality", "Luz na água", "Como a luz entra na água e brilha nela.", "Água"),
    e("water_reflection_ssr", "Reflexo rápido na água", "Completa o reflexo da água com o que já aparece na tela.", "Água"),
    e("water_reflection_res_x", "Largura do reflexo na água", "Tamanho da imagem refletida. Maior fica mais nítido.", "Água"),
    e("water_reflection_res_y", "Altura do reflexo na água", "Costuma ser a metade da largura.", "Água"),
    e("desired_fps", "", "", "Trabalho da placa"),
    e("graphics_quality_preset", "", "", "Trabalho da placa"),
    e("texture_quality", "", "", "Trabalho da placa"),
    e("sharpen_intensity", "", "", "Trabalho da placa"),
];

static BY_KEY: LazyLock<HashMap<&'static str, &'static Entry>> =
    LazyLock::new(|| ENTRIES.iter().map(|e| (e.key, e)).collect());

static LOCALE: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    #[derive(serde::Deserialize)]
    struct File {
        messages: HashMap<String, String>,
    }
    serde_json::from_str::<File>(include_str!("../../../../../locales/pt-BR.json"))
        .map(|f| f.messages)
        .unwrap_or_default()
});

/// The category of the Gráficos page that shows a group. None for groups of other pages.
pub fn topic(group: &str) -> Option<Topic> {
    Some(match group {
        BA | IM => Topic::General,
        UP | FG | LA | NR | SM => Topic::Nvidia,
        RY | RR | RL | RS => Topic::Rays,
        RT => Topic::Light,
        TX => Topic::Textures,
        DT => Topic::Scenery,
        GA => Topic::Advanced,
        _ => return None,
    })
}

/// What one value of a setting does, in a line. Only where its name does not say it.
pub fn choice(key: &str, raw: &str) -> Option<&'static str> {
    if key == "profile" {
        if raw == super::presets::CUSTOM {
            return Some("Os seus ajustes, do jeito que estavam antes de escolher uma predefinição.");
        }
        return super::presets::Preset::from_id(raw).map(super::presets::Preset::about);
    }
    Some(match (key, raw) {
        ("upscaler", "off") => "Usa o redimensionador do próprio jogo.",
        ("upscaler", "dlss") => "IA da NVIDIA, o indicado para placas RTX.",
        ("upscaler", "fsr") => "Da AMD. Não precisa de placa NVIDIA.",
        ("upscaler", "dittosr") => "Só funciona com um arquivo extra, que não vem no Shinka.",
        ("upscaler", "xess") => "Da Intel. Não precisa de placa NVIDIA.",
        ("upscaler_mode" | "rr_mode", "native") => "100% da resolução. Com DLSS é o DLAA, o mais nítido.",
        ("upscaler_mode" | "rr_mode", "ultra-quality") => "Desenha a 77% e amplia.",
        ("upscaler_mode" | "rr_mode", "quality") => "Desenha a 67% e amplia.",
        ("upscaler_mode" | "rr_mode", "balanced") => "Desenha a 58% e amplia.",
        ("upscaler_mode" | "rr_mode", "perf") => "Desenha a 50% e amplia.",
        ("upscaler_mode" | "rr_mode", "ultra-perf") => "Desenha a 33% e amplia. O menos nítido.",
        ("rr_mode", "default") => "Segue a Qualidade do upscaling.",
        ("dlss_preset", "default") => "Escolhe sozinho: K até Equilibrado, M e L nos modos mais leves.",
        ("dlss_preset", "j") => "Parecido com o K, com menos rastros e mais tremulação.",
        ("dlss_preset", "k") => "Imagem estável. É o do DLAA e do modo Qualidade.",
        ("dlss_preset", "l") => "Feito para Ultra desempenho.",
        ("dlss_preset", "m") => "Feito para Desempenho. No DLAA pode exagerar a nitidez.",
        ("fg_backend", "auto") => "Escolhe o método certo para a sua placa. Recomendado.",
        ("fg_backend", "off") => "Não cria quadros.",
        ("fg_backend", "dlss_streamline") => "DLSS pelo kit oficial da NVIDIA. Ritmo mais estável.",
        ("fg_backend", "dlss_ngx") => "DLSS sem o kit: o próprio jogo cuida do ritmo.",
        ("fg_backend", "fsr") => "Da AMD. Não precisa de placa NVIDIA.",
        ("fg_backend", "xess") => "Da Intel.",
        ("fg_backend", "mvfg") => "Método próprio do projeto, para qualquer placa.",
        ("fg_multiplier", "off") => "Só quadros reais.",
        ("fg_multiplier", "2x") => "1 quadro criado para cada real.",
        ("fg_multiplier", "3x") => "2 quadros criados para cada real.",
        ("fg_multiplier", "4x") => "3 quadros criados para cada real.",
        ("fg_multiplier", "5x") => "4 quadros criados para cada real.",
        ("fg_multiplier", "6x") => "5 quadros criados para cada real.",
        ("latency_mode", "off") => "Sem redução de atraso.",
        ("latency_mode", "reflex") => "Começa cada quadro o mais tarde possível. Recomendado.",
        ("latency_mode", "reflex_boost") => "Também segura a placa no clock máximo. Gasta mais energia.",
        ("latency_mode", "frame_warp") => "Ajusta a imagem pronta ao último movimento da câmera.",
        ("sharpen_mode", "nis") => "Filtro da NVIDIA.",
        ("sharpen_mode", "cas") => "Filtro da AMD. Funciona em qualquer placa.",
        ("rt_ultra", "off") => "Usa o ajuste original do jogo.",
        ("rt_ultra", "auto") => "O mesmo que Nítido.",
        ("rt_ultra", "crisp") => "Filtros de luz ajustados para mais nitidez.",
        ("rt_ultra", "max") => "Filtros de luz no ajuste mais forte.",
        ("rt_ultra", "raw") => "Reflexos sem filtro. Mostra chuvisco sem Ray Reconstruction.",
        ("rt_ultra", "rr") => "Reflexos sem filtro, para o Ray Reconstruction limpar.",
        ("mfg_unlocker", "auto") => "Age só em placas RTX 40.",
        ("texture_detail", "full") => "A textura original.",
        ("texture_detail", "1 level down") => "Metade do tamanho. Libera memória da placa.",
        ("texture_detail", "2 levels down") => "Um quarto do tamanho. Fica borrado de perto.",
        ("low_memory", "auto") => "Decide pela memória do PC.",
        ("low_memory", "on") => "Usa menos RAM e carrega mais vezes do disco.",
        ("low_memory", "off") => "Usa toda a RAM que o jogo pedir.",
        ("prewarm_tier", "smart") => "Prepara antes os shaders mais usados.",
        ("prewarm_tier", "essential") => "Só o mínimo. Abre mais rápido e engasga mais.",
        ("prewarm_tier", "full") => "Prepara todos. Demora mais para abrir e engasga menos.",
        ("frame_pacing", "manual") => "Usa o limite de quadros que você escolher.",
        ("frame_pacing", "auto_vrr") => "Calcula um limite logo abaixo do seu monitor.",
        ("window_mode", "borderless") => "Ocupa a tela toda e facilita trocar de janela.",
        ("window_mode", "fullscreen") => "O jogo toma conta da tela.",
        ("window_mode", "windowed") => "Uma janela comum.",
        _ => return None,
    })
}

pub fn entry(key: &str) -> Option<&'static Entry> {
    BY_KEY.get(key).copied()
}

pub fn locale(key: &str, part: &str) -> Option<&'static str> {
    LOCALE.get(&format!("setting.{key}.{part}")).map(String::as_str)
}

/// Text of one of the game's own parameters.
pub fn raw(key: &str) -> Option<&'static Entry> {
    RAW.iter().find(|e| e.key == key)
}

/// Parameters the game keeps and never reads (`NO_READER` in the runtime). Showing them would only confuse.
pub fn inert(key: &str) -> bool {
    matches!(key, "desired_fps" | "graphics_quality_preset" | "sharpen_intensity" | "texture_quality")
}
