# Aperçus des fichiers

[English](../previews.md)

Utilisez les flèches à l’écran ou au clavier pour parcourir les fichiers dans
l’ordre de la liste affichée. Les dossiers sont ignorés. Le filtre **Images**
permet de ne parcourir que les images. Le menu de l’aperçu permet de renommer,
déplacer, copier ou mettre un fichier à la corbeille. Après confirmation de la
mise à la corbeille, l’aperçu passe au fichier voisin.

La fenêtre et les flèches restent en place pendant la navigation, y compris sur
écran tactile. Un indicateur s’affiche pendant le chargement et le décodage.
Passer à un autre fichier annule le chargement en cours. L’ouverture manuelle
vaut pour le fichier sélectionné. LiteCloud ne précharge pas les fichiers
voisins.

## Chargement automatique ou manuel

Dans **Administration → Aperçus automatiques**, cliquez sur le crayon pour
modifier les seuils globaux. Le serveur exige une session d’administration avec
double authentification et un
[nouveau code de confirmation](administration.md#confirmer-une-modification-de-ladministration).

| Type           | Seuil automatique par défaut | Maximum configurable |
| -------------- | ---------------------------- | -------------------- |
| Images         | 20 Mio                       | 100 Mio              |
| PDF            | 10 Mio                       | 100 Mio              |
| Textes et code | 1 Mio                        | 4 Mio                |

Au-dessus du seuil, un bouton permet de charger l’aperçu. Réglez le seuil sur
zéro pour toujours demander une action. Une modification s’applique
immédiatement dans la session d’administration et au prochain chargement de page
pour les autres sessions.

Le navigateur décode les images JPEG, PNG, GIF, WebP, AVIF et BMP. Au-delà de 40
millions de pixels, leur ouverture demande une confirmation. Les limites
d’ouverture manuelle sont de 256 Mio pour une image et de 8 Mio pour un texte
afin de limiter la mémoire utilisée. Les autres fichiers restent
téléchargeables.

## PDF

Le lecteur [PDF.js](https://mozilla.github.io/pdf.js/) permet de faire défiler
le document, de sélectionner le texte, de changer de page, de zoomer, d’ajuster
à la largeur de la fenêtre et de lancer une recherche. Il affiche les pages
visibles et demande les parties du document dont il a besoin via des requêtes
HTTP Range. La lecture en continu et le préchargement automatique sont
désactivés. Certaines structures de PDF et une recherche dans tout le document
peuvent tout de même nécessiter le téléchargement intégral. Le seuil d’ouverture
automatique se fonde sur la taille totale du fichier.

Chaque requête porte `If-Match` pour éviter de mélanger deux versions d’un PDF
modifié. Fermer l’aperçu arrête le chargement et libère le document ainsi que le
processus de lecture en arrière-plan. Les scripts PDF, XFA et les liens externes
sont désactivés. Téléchargez les PDF protégés par mot de passe pour les ouvrir
dans une autre application. Le lecteur limite aussi le nombre de pixels des
images intégrées et des surfaces de rendu.

## Texte, Markdown et code

Les fichiers texte, Markdown, HTML, SVG et les fichiers de code courants
s’affichent comme du texte UTF-8. [Lowlight](https://github.com/wooorm/lowlight)
analyse la syntaxe dans une tâche en arrière-plan. Preact affiche le résultat
sans insérer le contenu du fichier comme du HTML. Si le langage est inconnu ou
que l’analyse dépasse cinq secondes, le texte reste visible sans coloration.
L’aperçu est en lecture seule.

Les textes longs sont découpés en parties d’environ 100 000 caractères pour
limiter le nombre d’éléments affichés et le coût de la coloration. Changer de
partie ou de fichier arrête l’analyse précédente. Téléchargez le fichier pour
obtenir le texte complet.

## Audio et vidéo

Cliquez sur **Lire** pour charger un média, quelle que soit sa taille. C’est à
ce moment que le navigateur charge le lecteur et demande les métadonnées.
[Video.js](https://videojs.org/) fournit les commandes en anglais et en
français. Le lecteur permet de se déplacer dans le média, de changer la vitesse
et d’afficher une vidéo en plein écran. Le décodage dépend du navigateur.

Une requête HEAD vérifie d’abord la session et la version du fichier. Le
navigateur lit ensuite `/api/v1/media` par portions HTTP Range. Le paramètre
`etag` identifie la version. Le cookie de session autorise l’accès à cette route
et seuls les types audio et vidéo pris en charge y sont servis. Les liens
publics passent par leurs propres routes.

Le serveur envoie le contenu en continu. Le navigateur choisit la quantité à
mettre en mémoire tampon et peut récupérer tout le contenu d’un petit fichier.
Fermer l’aperçu ou changer de fichier arrête la lecture. Les raccourcis du
lecteur et les flèches de navigation entre fichiers sont indépendants.

Les conteneurs vidéo pris en charge couvrent MP4/M4V, WebM, MOV, OGV, MKV et
AVI. Pour l’audio, la liste comprend MP3, WAV, Ogg/Opus, FLAC, M4A, AAC et WebM.
La lecture dépend des codecs disponibles côté navigateur. Les fichiers
illisibles dans l’aperçu restent téléchargeables. Le serveur laisse le débit et
le format d’origine. La diffusion vers un appareil distant est désactivée.

## Dépendances et déploiement

LiteCloud charge PDF.js, Lowlight et Video.js à la demande. Vite Static Copy
sert et copie les ressources PDF.js avec le reste de l’application, dont les
tâches de lecture, polices, tables CMap, profils et codecs. La politique de
sécurité du contenu (CSP) autorise les tâches et médias du même site, les
polices locales ou en mémoire et WebAssembly pour les codecs PDF. Les fichiers
et ressources d’aperçu sont hébergés par LiteCloud.

La feuille de style globale de Video.js est servie localement. Deux feuilles
internes statiques sont autorisées par leur empreinte dans la CSP.
`npm run test:scripts` vérifie ces empreintes. Les navigateurs récents prennent
également en charge les feuilles construites par les composants. Les notices
figurent dans `licenses/previews.txt`, la documentation du paquet et les
dossiers de ressources PDF.js.
