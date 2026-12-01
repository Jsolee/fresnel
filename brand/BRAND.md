# Plató · estudi de marca

> Un plató per a la teva app, dirigit des d'un xat.

## 1. Què és

Una app de Mac que posa captures i gravacions reals d'una app en dispositius 3D, amb llums d'estudi i moviments de càmera, i en treu imatges i vídeos per a Instagram, l'App Store o un llançament. Té un servidor MCP: Claude captura l'app en directe, en grava l'ús, escriu l'escena i la roda.

Quatre coses que són certes i que la competència no pot dir alhora:

1. **És un plató de veritat.** El renderer és literalment un estudi: terra i fons infinit (ciclorama), softboxes, ombres suaus, càmera amb òptica i profunditat de camp. No és una plantilla de foto amb un mòbil enganxat.
2. **El dirigeix la IA.** Escrius què vols en un xat i Claude fa de director: captura, grava, munta les preses i et retorna el vídeo.
3. **Filma l'app funcionant.** Grava ús real (scroll, tocs, escriure) d'una app en producció, no només captures estàtiques.
4. **És local i teu.** Rust i Metal al teu Mac: 55 ms per fotograma, sense pujar res, sense marca d'aigua, sense subscripció.

## 2. Per a qui

- **Primer:** qui fa apps i les ha de vendre sense equip de disseny. Desenvolupadors indie i equips petits (bitllets.cat, FROST, Niwa) que publiquen sovint i necessiten un reel per cada funcionalitat.
- **Després:** dissenyadors i agències que ja treballen amb Claude i volen passar de captura a vídeo sense After Effects.

Què volen: que el vídeo sembli fet per un estudi, en minuts, i que es vegi l'app de veritat. Què temen: plantilles que tothom reconeix, marques d'aigua, pagar una subscripció per a quatre vídeos l'any.

## 3. El mercat

| | Format | Preu | Fort | Feble |
|---|---|---|---|---|
| Ultramock | Web | Gratis amb marca d'aigua · Pro 10 $/mes | Dispositius detallats, MCP (beta, Pro) | Al núvol, 720p al pla gratuït, taronja i fosc com tothom |
| Rotato | App de Mac | Llicència des de 79 $ | Vídeo 4K/8K, ProRes amb alfa | Muntatge manual, sense IA |
| Shots.so | Web | Gratis | Imatges estàtiques boniques | Sense vídeo |
| Previewed | Web | 19 $/mes | Renders 3D estàtics | Sense animació |
| Screen Studio | App de Mac | Llicència | Gravacions de pantalla polides | No posa l'app en un dispositiu 3D |

Fonts: [comparativa Rotato/Shots](https://toolradar.com/compare/rotato-vs-shots), [guia 2026 de mockups en vídeo](https://autoae.online/blog/best-3d-mockup-video-makers-content-creators-2026), [preus de Rotato](https://rotato.app/buy), [ultramock.io](https://www.ultramock.io). Els preus són d'octubre-novembre de 2026.

**El forat:** ningú combina IA que dirigeix, gravació d'ús real i render local. Ultramock té l'MCP però al núvol i de pagament; Rotato és local però manual.

**Posicionament:** *El plató on Claude roda la teva app.* Per a qui fa apps i les vol ensenyar com un producte. A diferència d'Ultramock, és local, no té marca d'aigua i filma l'app funcionant.

## 4. El nom

El projecte va néixer com a SexyMock: enganxós, però incòmode en un context professional (un local que publica un reel no vol «made with SexyMock») i descriu el resultat, no el que és.

Candidats, tots des d'una veritat del producte:

| Nom | Idea | Per què no |
|---|---|---|
| **Plató** | El set on es roda: llums, càmera, fons infinit | — |
| Mostra | Exposar, ensenyar (català i italià) | Porta a vitrines de museu: serif, cartel·les, el look per defecte |
| Claqueta | La pissarra que obre cada presa | La icona de claqueta és el clixé de totes les apps de vídeo |
| Rodatge | Rodar una pel·lícula | Difícil de pronunciar fora d'aquí |
| Softbox | La llum d'estudi del shader | Nom genèric, ple de productes |

**Plató** guanya: és la paraula catalana exacta per al lloc on es filma, s'entén en castellà, i en anglès sona a Plato (les formes ideals: el mockup és la forma ideal de l'app). Organitza el producte: preses, càmera, llums, el terra, la marca on es posa cada dispositiu. Cerca de novembre de 2026: cap eina de mockups ni de vídeo amb aquest nom (només *Platio*, un constructor d'apps de negoci). En codi i URLs s'escriu `plato`.

## 5. Tres direccions

1. **El plató (triada).** Vocabulari de rodatge. Negre mat de cinefoil, com les teles i el paper d'alumini negre que tallen la llum; un sol color, el rosa fluorescent de la cinta *spike* que marca al terra on va cada actor. Lletra condensada i pesant, com les etiquetes de les maletes d'equip.
2. **La vitrina.** Blanc de galeria, peanyes, cartel·les amb serif. Descartada: és el look per defecte de 2026.
3. **La llum.** Tot és una ratlla de llum sobre negre, ambre de tungstè contra blau de dia. Descartada: l'ambre és el taronja d'Ultramock i els reflexos amb degradat són el clixé del «premium».

## 6. Sistema

### La idea

Al plató, abans de rodar, l'equip enganxa cinta de colors al terra: és la *marca*, el lloc exacte on es posa cada actor. A Plató, la marca rosa diu on va la teva app. És l'únic color de la marca i sempre vol dir el mateix: **aquí**.

### Símbol

Un mòbil dret sobre la seva marca de cinta. Funciona en un color (la cinta separada per un buit), a 16 px i com a icona de Mac. No és una lletra en un quadrat, ni un clixé de càmera o claqueta.

### Logotip

`PLATÓ` en majúscules condensades, dibuixades a mà sobre una graella de 100 d'altura i traç de 22. L'accent de la Ó és un tros de cinta *spike*, amb les puntes estripades. És l'única peça de color del logotip.

### Color

| Nom | Hex | Ús |
|---|---|---|
| Cinefoil | `#121211` | Fons, el plató |
| Flag | `#1c1c1a` | Panells |
| Duvetyne | `#2a2a27` | Controls |
| Grip | `#9a9a94` | Text secundari (6,6:1 sobre cinefoil) |
| Paper | `#f1f1ef` | Text principal (16,6:1) |
| Cyc | `#e6e6e3` | La versió clara, el fons infinit blanc |
| **Spike** | `#ff3d8b` | L'únic accent: la marca, la selecció, el capçal, el botó de render (5,6:1 sobre cinefoil) |
| Spike fosc | `#c2165f` | El rosa sobre fons clar (4,7:1 sobre cyc) |

Fons plans, sense degradats ni opacitats en escala. El rosa ocupa menys del 5 % de qualsevol superfície.

### Tipografia

- **Logotip:** dibuixat, no és cap font.
- **Display:** Anton (OFL), en majúscules i només per al moviment gran d'una peça (un titular, una portada). Ve dels cartells de cinema i teatre de lletra condensada.
- **Text i interfície:** SF Pro, la del sistema. Una família, dos pesos (regular i medium). Tracking 0.
- **Mono:** IBM Plex Mono, només per a codi i xifres (temps de la línia de temps, JSON).

### Veu

1. **Parla com l'equip d'un rodatge:** frases curtes, verbs concrets, el vocabulari del set (presa, càmera, marca, llums). Res de «revoluciona» ni «potencia».
2. **Ensenya, no promet.** Cada afirmació va amb un fotograma renderitzat.
3. **Català primer, anglès per al món.** Mai barrejats en una mateixa frase.

Exemples: «Grava l'app funcionant.» · «Tres preses, dotze segons, a punt per a Instagram.» · «Renderitzat al teu Mac en 51 segons.»

### Sí i no

- Sí: negre pla, un toc de rosa on hi ha l'acció, el producte ocupant la pantalla.
- Sí: imatges fetes amb Plató mateix. La marca s'ensenya amb el que fa.
- No: degradats, resplendors de colors, el rosa en fons grans o en text llarg.
- No: claquetes, bobines, càmeres de cine dibuixades, «Llums, càmera, acció».
- No: lletres en quadrats arrodonits, pastilles al voltant de paraules, majúscules espaiades als subtítols.

## 7. On viu

| Lloc | Peça |
|---|---|
| Dock i Finder | Icona `brand/icon/AppIcon.icns` |
| Barra de l'editor | Logotip en paper amb l'accent rosa |
| Favicon i avatar | Símbol |
| README i xarxes | Imatges renderitzades amb Plató sobre cinefoil |
| Vídeos fets amb Plató | Res: el vídeo és de l'app del client, sense marca d'aigua |
