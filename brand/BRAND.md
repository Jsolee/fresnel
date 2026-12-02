# Fresnel · estudi de marca

> Your app, under studio light.

Segona ronda. La primera (Plató, la metàfora del rodatge, la cinta rosa i unes majúscules gruixudes i arrodonides) no encaixava: ni el nom, ni el concepte, ni el color, ni el to, que no semblava una eina per a dissenyadors professionals. Aquesta ronda parteix d'una direcció decidida amb en Joan: **òptica i llum**.

## 1. Què és

Una app de Mac que posa pantalles reals d'una app en funcionament (captures i gravacions d'ús) dins de dispositius 3D, les il·lumina com un producte i en treu imatges i vídeos. Claude la dirigeix per MCP: captura l'app, grava com s'usa, tria plató, llum i càmera, revisa i renderitza.

El que la fa diferent, en una frase: **tracta una app com un fotògraf de producte tracta un objecte**: amb llum que dibuixa les vores, òptica de veritat i un estudi.

## 2. Per a qui

Dissenyadors de producte i d'interfícies, estudis i fundadors-dissenyadors que publiquen sovint i presenten el seu treball: llançaments, casos d'estudi, Instagram, App Store, portfoli.

- **Què valoren:** l'ofici. Notaran un reflex mal posat, una ombra falsa o un desenfocament barat. Volen control (llum, lent, càmera) i velocitat.
- **Què rebutgen:** plantilles que tothom reconeix, mockups enganxats sobre un fons pla, marques d'aigua, eines que semblen de màrqueting.
- **On treballen:** al vespre, a l'escriptori, amb un monitor calibrat al costat de Figma, la llum baixa perquè els colors es vegin bé.

Aquesta última frase decideix el tema: **fosc**. No perquè les eines "quedin bé fosques", sinó perquè l'estudi és fosc i la llum és el material.

## 3. Mercat

| | Format | Preu | Fort | Feble |
|---|---|---|---|---|
| Ultramock | Web | Pro 10 $/mes | Dispositius detallats, MCP en beta | Al núvol, 720p i marca d'aigua al pla gratuït, taronja i fosc |
| Rotato | App de Mac | Des de 79 $ | Vídeo 4K/8K, ProRes amb alfa | Muntatge manual, sense IA |
| Shots.so | Web | Gratis | Imatges boniques | Sense vídeo |
| Previewed | Web | 19 $/mes | Renders estàtics | Sense animació |

Fonts: [comparativa Rotato/Shots](https://toolradar.com/compare/rotato-vs-shots), [guia 2026 de mockups en vídeo](https://autoae.online/blog/best-3d-mockup-video-makers-content-creators-2026), [preus de Rotato](https://rotato.app/buy), [ultramock.io](https://www.ultramock.io).

**Posicionament:** Fresnel és l'estudi de llum per a dissenyadors que presenten software com un producte. A diferència d'Ultramock, roda al teu Mac, filma l'app en ús real i el dirigeix Claude.

## 4. El nom

Candidats, tots de l'òptica i la llum:

| Nom | Idea | Decisió |
|---|---|---|
| **Fresnel** | El focus d'estudi i de cinema amb lent d'anells; i l'efecte que fa brillar el vidre i el metall a les vores | **Triat** |
| Specular | La lluentor sobre una superfície brillant | Massa tècnic i fred |
| Llum | La paraula catalana, doble L memorable | Fora d'aquí es pronuncia "lum" |
| Sweep | La corba de paper dels estudis de producte | Paraula comuna, impossible de cercar |
| Halation | La resplendor del cel·luloide | Ja hi ha dues apps de fotos amb aquest nom |

**Fresnel** (es pronuncia "fre-nel") té dos sentits i tots dos són el producte. És el focus amb lent de Fresnel, el llum clàssic de cinema i teatre. I és l'efecte de Fresnel, la raó física per la qual el vidre d'una pantalla i el marc d'un mòbil brillen a les vores quan la llum els toca de biaix. El shader de l'app el calcula a cada píxel. Cerca de desembre de 2026: cap eina de disseny ni de mockups amb aquest nom; només un framework de Pascal ("Project Fresnel").

En codi, `fresnel`.

## 5. Tres direccions dins de la llum

1. **Gravat òptic (triada).** Negre profund, una sola llum càlida de tungstè, majúscules amples i fines com les que porten gravades els barrils de les lents. Precís, tranquil, car.
2. **Espectre.** El blanc que es descompon en colors en passar per un prisma: un degradat d'arc de Sant Martí com a signe. Descartada: és el degradat decoratiu de sempre i allunya la mirada del producte.
3. **Paper de llum.** Fons clar, ombres suaus i físiques, com una taula de producte amb llum de finestra. Descartada: els renders brillen menys sobre clar i la frase del lloc de treball (vespre, llum baixa) demana fosc.

## 6. Sistema

### La idea

La llum que toca la vora d'una pantalla. Quan el contrallum frega un mòbil fosc, l'únic que veus és el perfil del vidre i del metall que s'encén: l'efecte Fresnel. Fresnel fa exactament això amb les apps. La marca només mostra aquesta vora encesa.

### Símbol: la vora

Un rectangle de cantonades arrodonides (una pantalla) del qual només es veu la vora tocada per la llum: gruixuda a la cantonada de dalt a la dreta, on cau el contrallum, i que es va aprimant fins a desaparèixer. Geometria: el rectangle menys el mateix rectangle desplaçat cap avall a l'esquerra. Funciona en un color i a 16 px.

Conceptes descartats: els anells concèntrics de la lent (es llegeixen com una diana o com ones de ràdio) i el perfil serrat de la lent (massa tècnic per a un símbol petit).

### Logotip

`FRESNEL` en majúscules amples i de traç fi, dibuixades sobre una graella de 100 d'alçada amb traç de 11, i espaiades com un gravat de lent. No és cap font: són traçats.

### Color

Estratègia contenida: negres tenyits de càlid i una sola llum.

| Nom | OKLCH | Hex | Ús |
|---|---|---|---|
| Ink | 0.145 0.004 75 | `#0b0a08` | Fons, l'estudi |
| Ink 2 | 0.185 0.005 75 | `#141210` | Superfícies |
| Ink 3 | 0.255 0.006 75 | `#252220` | Controls, línies |
| Ash | 0.72 0.009 80 | `#a8a49e` | Text secundari (8:1 sobre ink) |
| Bone | 0.955 0.008 85 | `#f3f0ea` | Text (17:1) |
| **Tungsten** | 0.885 0.075 78 | `#f5d4a1` | La llum: el símbol, l'acció principal, el focus (14:1 sobre ink) |

Tungsten és la llum d'un focus de Fresnel a 3200 K. Només s'encén on hi ha llum o acció; mai en superfícies grans.

### Tipografia

- **Logotip:** dibuixat.
- **Web:** Archivo (Omnibus-Type, OFL), una sola família: amplada expandida i pes fi per als titulars (el gravat de la lent), amplada normal per al text.
- **App:** SF Pro, la del sistema.
- **Codi i xifres:** la monoespaiada del sistema (SF Mono).

### Veu

| Tret | Vol dir | Sí | No |
|---|---|---|---|
| Exacte | Termes de llum i òptica, ben fets servir | "Un contrallum de 3200 K retalla la vora" | "Il·luminació increïble" |
| Tranquil | Frases curtes, cap superlatiu | "Renderitzat al teu Mac en 51 s" | "Revoluciona els teus llançaments" |
| D'ofici | Parla com un director de fotografia a un dissenyador | "Pinta la vora, no la pantalla" | "Fes que la teva app brilli ✨" |

Anglès primer per al món, català disponible. Mai barrejats en una frase.

### Missatges

- **Principal:** Your app, under studio light.
- **Filma l'app de veritat.** Captura i grava l'ús real en un navegador real.
- **Il·lumina-la com un producte.** Platós 3D, focus, contrallums, lent i càmera.
- **Dirigeix-la des d'un xat.** Claude captura, compon, revisa i renderitza.
- **Al teu Mac.** Metal, 8 mostres per fotograma, sense pujar res, sense marca d'aigua.

### Sí i no

- Sí: foscor com a escenari, una sola llum, el producte omplint el quadre.
- Sí: imatges renderitzades amb Fresnel mateix.
- No: degradats d'arc de Sant Martí, resplendors de colors, el tungstè en fons grans.
- No: icones de càmera, d'obturador o de diafragma; destells de lent.
- No: lletres dins de quadrats arrodonits, pastilles al voltant de paraules, majúscules espaiades als subtítols.

## 7. On viu

| Lloc | Peça |
|---|---|
| Dock | Icona renderitzada: un mòbil a les fosques amb només la vora encesa (a 16 i 32 px, el símbol pla) |
| Barra de l'editor | Logotip en bone |
| Favicon i avatar | Símbol en tungstè sobre ink |
| Web | https://fresnel.jsolee.workers.dev |
| Vídeos fets amb Fresnel | Res: el vídeo és del client, sense marca d'aigua |
