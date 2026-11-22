# Partages publics

[English](../public-shares.md)

Depuis 0.10.0, un utilisateur peut partager un fichier en lecture seule avec une
personne sans compte LiteCloud. Il peut créer plusieurs liens indépendants pour
un même fichier. Les dossiers, dépôts de fichiers et partages entre comptes ne
sont pas pris en charge dans cette première version.

## Créer et retrouver un lien

Dans le menu d'un fichier, choisir **Partager par lien**, puis **Créer un
lien**. Le mot de passe et les deux dates sont facultatifs. Le destinataire peut
télécharger le fichier et utiliser les lecteurs d'aperçu habituels. Les seuils
d'aperçu du serveur restent applicables, ainsi que le déclenchement volontaire
de la lecture audio et vidéo.

Un badge de partage apparaît près du fichier en liste et en grille, tant qu'il
possède un lien actif ou programmé. Cliquer dessus rouvre la gestion des liens.
**Mes partages**, chargé à la demande, regroupe tous les liens du compte, y
compris les liens expirés. Il permet de recopier, modifier et révoquer un lien.
Les changements et l'actualisation explicite suffisent ; aucun polling permanent
de cette liste n'est nécessaire.

## Mot de passe et période

Le mot de passe suit la limite des comptes : 8 caractères minimum, 1 024 octets
maximum. Dans une modification, un champ vide conserve la protection actuelle ;
décocher **Protéger par mot de passe** la retire. Le mot de passe n'est jamais
renvoyé au propriétaire. Transmettre le mot de passe séparément du lien.

- Sans début, le lien est accessible dès sa création.
- Sans fin, aucune expiration n'est appliquée.
- Les deux bornes peuvent être définies séparément.
- Le début est inclus et la fin exclue. Lorsque les deux sont présents, la fin
  doit être strictement postérieure au début.

La saisie utilise le fuseau du navigateur, affiché dans la modale. SQLite stocke
des secondes UTC et l'autorisation utilise l'horloge du serveur. Les secondes
d'une date définie par API sont conservées lorsqu'un champ n'est pas modifié.
L'expiration fonctionne sans tâche planifiée.

## Accès public et sécurité

Le lien prend la forme `/s#token=…`, avec un secret aléatoire de 256 bits. Le
fragment reste dans l'adresse pour pouvoir rouvrir et transmettre ce lien
réutilisable ; il n'est pas envoyé dans les URL des requêtes HTTP. Le navigateur
présente le secret dans le corps d'un POST sur la même origine. Ne pas
configurer le reverse proxy pour journaliser les corps, cookies ou en-têtes
d'autorisation.

Un partage protégé ne révèle ni nom, ni taille, ni chemin avant déverrouillage.
Le mot de passe est haché avec Argon2id et le calcul partage le sémaphore
mémoire des connexions : un seul calcul à la fois. Les ouvertures ont leur
propre budget de 30 requêtes par minute pour l'instance, distinct du budget des
connexions. Cinq mots de passe erronés bloquent ce lien pendant une minute. Le
compteur est conservé dans SQLite.

Après déverrouillage, un jeton distinct autorise la lecture pendant une heure.
Son cookie `HttpOnly`, `SameSite=Strict` et `Secure` en HTTPS est limité aux
routes de ce partage. Il n'ouvre aucune session utilisateur. Une nouvelle
ouverture de la page protégée peut redemander son mot de passe.

Chaque requête, y compris HEAD et les portions HTTP Range, vérifie le partage,
son propriétaire actif, la période et le jeton temporaire. Le fichier est lu en
streaming avec les limites de téléchargements existantes. Les lecteurs restent
côté navigateur et le contenu actif n'est pas servi comme une page HTML.

Une modification du mot de passe ou des dates révoque les accès temporaires,
mais conserve le lien. Une révocation refuse les nouvelles requêtes ; un
téléchargement déjà accepté peut se terminer et une copie téléchargée ne peut
pas être retirée.

Le lien suit les renommages et déplacements faits par LiteCloud, sans donner de
droits sur les autres fichiers. Une copie n'hérite pas des liens. Une mise à la
corbeille supprime les liens ; restaurer le fichier ou recréer son nom ne les
réactive pas. Changer ou réinitialiser le mot de passe du compte, modifier sa
protection 2FA, désactiver le compte ou révoquer tous ses accès supprime aussi
les liens publics. Les fichiers restent conservés.

SQLite conserve l'empreinte SHA-256 du secret et une copie chiffrée par
XChaCha20-Poly1305, afin que le propriétaire puisse recopier un lien existant.
Le contexte authentifié lie le secret au propriétaire et à son empreinte ; il
est distinct du contexte TOTP. La clé demeure `.mfa-key`, avec son nom
historique. Sauvegarder la base et la clé ensemble, même sans 2FA. La
restauration d'une sauvegarde révoque tous les liens et accès temporaires.

Les limites sont de 1 000 liens par compte, 32 accès temporaires par lien et 2
048 accès temporaires pour l'instance. Les accès expirés sont nettoyés lors des
ouvertures, sans nouveau service.

## API

Les sessions et jetons d'application sont revérifiés dans la transaction de
création, modification ou révocation. Une requête restée en attente ne peut pas
créer un nouvel accès après la révocation de ses identifiants.

Avant un déplacement, les liens de la source sont suspendus dans SQLite, puis
réactivés seulement après la mise à jour complète de l'index. Les liens d'une
suppression ou d'une destination remplacée par copie ou déplacement sont
révoqués avant la modification du disque. Un nouvel envoi qui remplace le
contenu du même fichier conserve ses liens ; un aperçu déjà ouvert doit être
rouvert lorsque sa version change. Une interruption ou erreur intermédiaire ne
permet donc pas à un ancien lien de pointer vers un fichier privé recréé au même
chemin. Un lien resté suspendu est signalé dans **Mes partages** : le révoquer
et en créer un nouveau pour publier à nouveau le fichier voulu.

Au plus quatre téléchargements publics peuvent rester ouverts simultanément, sur
les huit téléchargements de l'instance. Les lecteurs publics ne peuvent donc pas
occuper tous les créneaux des accès privés. Le créneau reste réservé pendant la
lecture du flux et est libéré à la fin ou à la déconnexion du client.

Les propriétés WebDAV `oc:share-types` et `oc:permissions` signalent les
fichiers qui possèdent un lien actif ou programmé aux clients authentifiés.

L'API web authentifiée expose `GET` et `POST /api/v1/shares`, puis `PUT` et
`DELETE /api/v1/shares/{id}`. Une liste peut être filtrée par `path`. Le PUT
remplace les deux bornes : `null` ou une borne absente signifie aucune limite.
Un mot de passe absent conserve l'ancien ; une chaîne vide le retire.

L'API OCS utilise `/ocs/v2.php/apps/files_sharing/api/v1/shares`, avec les mêmes
opérations et contrôles de propriétaire. Seul `shareType=3` et `permissions=1`
est accepté. Les jetons d'application Nextcloud peuvent l'utiliser avec
`OCS-APIRequest: true`. Les corps encodés comme formulaire et JSON sont
acceptés. Les listes de destinataires sont vides ; aucun partage nominatif n'est
annoncé.

OCS expose le mot de passe sous l'indicateur `redacted`, jamais son empreinte,
et l'expiration `expireDate`. Une date `AAAA-MM-JJ` est interprétée à minuit UTC
; un instant RFC 3339 est aussi accepté. La borne de début reste un réglage web.
L'URL renvoyée contient le fragment LiteCloud ; aucun secret n'est placé dans un
chemin ou un paramètre de téléchargement public. Le WebDAV public Nextcloud
n'est pas implémenté. La compatibilité des parcours complets reste à valider
avec les applications réelles.

La migration SQLite 8 ajoute les tables de liens et d'accès temporaires, avec
index et suppression liée aux identités des fichiers. `time` est la seule
nouvelle dépendance Rust : elle valide les dates calendaires OCS et les instants
RFC 3339 sans réimplémenter un calendrier ni embarquer une base de fuseaux.
Aucune bibliothèque frontend ni infrastructure supplémentaire n'est ajoutée.

Références :
[API OCS Nextcloud](https://docs.nextcloud.com/server/stable/developer_manual/client_apis/OCS/ocs-share-api.html),
[fragments URI](https://developer.mozilla.org/en-US/docs/Web/URI/Reference/Fragment),
[hachage des mots de passe](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html)
et
[contrôles d'accès](https://cheatsheetseries.owasp.org/cheatsheets/Authorization_Cheat_Sheet.html).
