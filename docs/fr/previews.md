# Aperçus des fichiers

[English](../previews.md)

Depuis 0.8.0, l'aperçu permet de parcourir les fichiers dans l'ordre de la liste
visible, avec les chevrons latéraux ou les flèches du clavier. Les dossiers sont
ignorés ; le filtre Images permet de parcourir seulement les photos. Le menu
vertical propose les actions habituelles. Une mise à la corbeille demande
confirmation, puis passe au fichier voisin. Déplacer, copier ou renommer
réutilise les dialogues existants.

Depuis 0.8.1, la fenêtre et les chevrons gardent leur position pendant la
navigation, y compris sur écran tactile. Un indicateur reste visible pendant le
téléchargement et le décodage de l'image. Passer au fichier suivant annule le
chargement précédent ; aucune photo voisine n'est préchargée. L'accord pour un
aperçu volontaire reste propre à chaque fichier.

## Chargement automatique ou volontaire

Dans Administration, la section Aperçus automatiques affiche les seuils en
lecture seule. Le crayon ouvre leur modification. Ce réglage global exige un
compte administrateur, un TOTP configuré et une session ayant validé le 2FA ;
les jetons d'application ne peuvent pas le modifier.

| Type           | Seuil automatique initial | Maximum configurable |
| -------------- | ------------------------- | -------------------- |
| Images         | 20 Mio                    | 100 Mio              |
| PDF            | 10 Mio                    | 100 Mio              |
| Textes et code | 1 Mio                     | 4 Mio                |

Une valeur de zéro demande toujours une ouverture volontaire. Au-dessus du
seuil, l'aperçu affiche un bouton sans demander le contenu du fichier au
serveur. Les réglages sont lus une fois à l'ouverture de l'espace ; une
modification s'applique immédiatement à la session administrateur, et au
prochain chargement de page pour les autres sessions.

Les images JPEG, PNG, GIF, WebP, AVIF et BMP utilisent le décodeur du
navigateur. Une image de plus de 40 millions de pixels peut également être
affichée après confirmation. L'ouverture manuelle conserve une limite de 256 Mio
pour les images et 8 Mio pour les textes afin de borner les buffers. Les autres
formats restent téléchargeables.

## PDF

Le lecteur utilise le composant PDFViewer de
[PDF.js](https://mozilla.github.io/pdf.js/), et non un moteur de rendu propre à
LiteCloud. Il fournit le défilement continu, la sélection du texte, la
navigation par page, le zoom, l'ajustement à la largeur et la recherche. Les
pages visibles sont gérées par la bibliothèque ; elles ne sont pas toutes
rendues simultanément.

PDF.js utilise les requêtes HTTP Range de LiteCloud pour demander les portions
nécessaires. Le streaming et le préchargement intégral automatiques de PDF.js
sont désactivés. Un petit fichier ou certaines structures de PDF peuvent
néanmoins nécessiter tout leur contenu. La recherche dans le document peut
également demander des pages supplémentaires à l'initiative de l'utilisateur. Le
seuil automatique se base sur la taille totale connue, même si le lecteur peut
ensuite accéder au document par portions.

Chaque requête porte un If-Match. Le serveur refuse un fichier modifié entre
deux requêtes plutôt que de mélanger les versions d'un PDF. La fermeture de
l'aperçu arrête le chargement, libère le document et détruit son worker.

Les scripts PDF et XFA ne sont pas activés. Les liens externes sont désactivés
dans ce premier lecteur. Les PDF protégés par mot de passe restent à ouvrir dans
une application après téléchargement. Les canvases et les images intégrées ont
des limites de pixels pour protéger le navigateur.

## Texte, Markdown et code

TXT, Markdown et les extensions courantes de code sont lus comme texte UTF-8. La
coloration utilise [Lowlight](https://github.com/wooorm/lowlight), fondé sur
Highlight.js, dans un worker interrompu s'il dépasse cinq secondes. Les langages
non disponibles gardent un rendu en texte simple.

Les jetons sont rendus avec Preact : aucun HTML du fichier n'est injecté dans la
page, y compris pour HTML et SVG. Markdown est affiché comme source avec
coloration. Le lecteur reste strictement en lecture seule ; il ne possède aucun
point d'entrée pour enregistrer un fichier modifié.

Les textes longs sont présentés par parties d'environ 100 000 caractères pour
limiter le DOM et le travail de coloration. Le document complet reste disponible
au téléchargement. Les workers sont arrêtés en changeant de fichier ou de
partie. Aucun fichier voisin n'est téléchargé pour préparer la galerie.

## Audio et vidéo

La lecture audio et vidéo demande toujours un clic sur **Lire**, quelle que soit
la taille du fichier ou les seuils automatiques. Avant ce clic, aucun contenu ni
métadonnée du média n'est demandé et le lecteur n'est pas chargé.

Le lecteur utilise les composants HTML et les interfaces Neutral de
[Video.js](https://videojs.org/), avec commandes en anglais ou en français. Les
contrôles, le déplacement dans le média, la vitesse et le plein écran vidéo
s'appuient sur la bibliothèque et sur le décodeur natif du navigateur.

Après le clic, une requête HEAD vérifie la session et la version du fichier. Le
navigateur lit ensuite directement `/api/v1/media`, avec les cookies de session
habituels et les requêtes HTTP Range. Le paramètre `etag` fixe la version sur
chaque requête ; il ne constitue pas une autorisation d'accès. Les jetons
d'application et les URL sans session navigateur valide ne permettent pas de
lire les médias. Seuls les types audio et vidéo de la liste autorisée sont
servis par cette route ; les téléchargements ordinaires gardent leurs en-têtes.

Le serveur transmet les octets sans lire le média entier en RAM, le convertir ou
générer des miniatures. Le navigateur décide de la quantité mise en tampon et
peut télécharger intégralement les petits fichiers. La fermeture ou le
changement de fichier arrête le lecteur et retire sa source. Les raccourcis du
lecteur ne déclenchent pas la navigation entre fichiers.

Les conteneurs proposés sont MP4/M4V, WebM, MOV, OGV, MKV et AVI pour la vidéo,
ainsi que MP3, WAV, Ogg/Opus, FLAC, M4A, AAC et WebM audio. Leur présence dans
l'interface ne garantit pas la prise en charge des codecs qu'ils contiennent. Un
format non lisible affiche une explication et reste téléchargeable. Il n'y a ni
transcodage ni adaptation automatique du débit.

Le lecteur et ses traductions sont servis localement, sans service externe ni
module de mesure d'audience. La diffusion vers un appareil distant est
désactivée : elle demanderait un mécanisme d'accès distinct pour cet appareil.
Les styles globaux Video.js sont servis par une feuille du même site. La CSP
autorise par empreinte seulement les deux feuilles statiques internes des
composants poster et miniature ; aucun style inline arbitraire n'est autorisé.
Le contrôle `test:scripts` vérifie ces empreintes lors des mises à jour de la
bibliothèque. Les deux icônes contenant des styles d'animation inline gardent
leur dessin statique. Les navigateurs récents utilisent les feuilles de style
construites des composants pour leur interface interne.

## Dépendances et déploiement

PDF.js 6.5.438, Lowlight 3.3.0 et Video.js HTML 10.3.0 sont des dépendances
frontend verrouillées. Le premier fournit le lecteur et ses décodeurs, le second
un arbre de jetons qui évite d'insérer du HTML pour la coloration, et Video.js
les commandes des lecteurs audio et vidéo. Vite Static Copy 4.1.1 est une
dépendance de développement pour servir et copier les ressources PDF.js sans
CDN. Les workers, polices, CMaps, profils et codecs sont servis localement. Les
bibliothèques lourdes ne sont chargées qu'en ouvrant le lecteur concerné. Les
licences sont fournies dans `licenses/previews.txt`, dans la documentation du
paquet et auprès des ressources spécifiques à PDF.js.

La CSP autorise les workers du même site, les polices locales ou en mémoire et
WebAssembly pour les codecs PDF, ainsi que les médias du même site. Elle
n'autorise ni scripts inline, ni évaluation JavaScript arbitraire, ni CDN. Les
aperçus affichent les contenus sans iframe ni objet HTML actif.

La première ouverture en 0.8.0 applique le schéma SQLite 6, qui conserve les
seuils et les totaux de stockage. Les sauvegardes natives les conservent. Avant
installation, sauvegarder SQLite avec sa clé MFA suivant la
[procédure d'administration](administration.md). Un retour à un binaire 0.7.x
exige la base correspondante d'avant migration.
