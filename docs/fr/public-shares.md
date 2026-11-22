# Partages publics

[English](../public-shares.md)

Un lien public donne accès en lecture à un fichier individuel, même à une
personne qui n’a pas de compte. Vous pouvez créer plusieurs liens pour le même
fichier. Les dossiers, les dépôts de fichiers et le partage entre comptes
restent hors périmètre.

## Créer et retrouver un lien

Dans le menu du fichier, sélectionnez **Partager par lien**, puis **Créer un
lien**. Le mot de passe et les dates sont facultatifs. Le destinataire peut
télécharger le fichier et utiliser les [aperçus](previews.md), avec les mêmes
seuils et la même lecture audio ou vidéo à la demande.

Un badge apparaît en liste et en grille si le fichier a un lien actif ou
programmé. Cliquez sur ce badge pour gérer les liens du fichier. **Mes
partages** affiche tous les liens du compte, y compris ceux qui ont expiré. Vous
pouvez y recopier, modifier ou révoquer un lien. La liste se met à jour après
une modification ou lorsque vous cliquez sur **Actualiser**.

## Mot de passe et période

Choisissez au moins 8 caractères et au plus 1 024 octets. Lors d’une
modification, laisser le champ vide conserve le mot de passe en place.
Désactivez **Protéger par mot de passe** pour le retirer. Le serveur ne renvoie
pas le mot de passe au propriétaire. Transmettez-le à part.

La date de début et la date de fin sont indépendantes. Sans début, le lien est
accessible dès sa création. Sans fin, il reste valable jusqu’à révocation. Le
lien devient accessible à l’heure de début et cesse de l’être à l’heure de fin.
Si vous renseignez les deux, la fin doit être après le début.

Le formulaire affiche le fuseau horaire du navigateur. SQLite stocke le nombre
de secondes en UTC et le serveur vérifie la période avec sa propre horloge. Il
conserve la précision à la seconde d’une date fixée par API tant que le champ
correspondant reste intact. L’expiration est vérifiée à chaque accès.

## Accès public et révocation

Le lien est de la forme `/s#token=…`. Son secret est aléatoire et contient 256
bits. Le fragment reste dans l’adresse pour permettre de rouvrir et partager le
lien. Le navigateur envoie le secret dans le corps d’une requête POST sur la
même origine. Gardez les corps, cookies et en-têtes d’autorisation hors des
journaux du proxy.

Un lien protégé masque les métadonnées tant que le mot de passe n’a pas été
validé. Le serveur utilise Argon2id et partage la limite d’un calcul de mot de
passe à la fois avec les connexions. L’ouverture des liens a son propre plafond
de 30 requêtes par minute, à l’échelle de l’instance. SQLite garde le nombre
d’échecs. Après cinq erreurs, le lien est bloqué une minute.

Une fois le mot de passe validé, un cookie limité aux routes du lien autorise la
lecture pendant une heure. Il est marqué `HttpOnly` et `SameSite=Strict`, avec
`Secure` en HTTPS. Rouvrir le lien peut demander de saisir à nouveau le mot de
passe. Chaque requête, y compris HEAD et HTTP Range, vérifie le lien, le compte
du propriétaire, la période et le droit temporaire. Les téléchargements publics
peuvent utiliser quatre des huit téléchargements simultanés. Un téléchargement
garde sa place jusqu’à la fin ou à la déconnexion du client.

Modifier le mot de passe ou les dates révoque les accès temporaires et conserve
le lien. Révoquer le lien bloque les nouvelles requêtes. Un transfert déjà
accepté peut se terminer, et le destinataire garde les copies qu’il a
téléchargées.

Un lien suit le fichier si vous le renommez ou le déplacez dans LiteCloud. Une
copie a sa propre identité. La mise à la corbeille révoque les liens du fichier,
y compris si vous le restaurez ensuite. Changer ou réinitialiser le mot de passe
du compte, modifier son second facteur, désactiver le compte ou révoquer tous
ses accès révoque également ses liens publics.

SQLite conserve l’empreinte SHA-256 du secret et une copie chiffrée par
XChaCha20-Poly1305 afin que le propriétaire puisse recopier le lien. Le
chiffrement associe le secret au propriétaire et à son empreinte, avec un
contexte distinct de celui du TOTP. Gardez `.mfa-key` avec SQLite, même sans
double authentification. Une restauration révoque tous les liens publics et
leurs accès temporaires. Les limites sont de 1 000 liens par compte, 32 accès
temporaires par lien et 2 048 par instance. Les accès expirés sont nettoyés lors
des ouvertures.

## API

Le serveur revérifie la session ou le mot de passe d’application dans la
transaction de création, modification ou révocation. Les liens de la source sont
suspendus pendant un déplacement et rétablis après la mise à jour de l’index. En
cas de suppression ou de remplacement d’une destination par copie ou
déplacement, LiteCloud révoque les liens touchés avant d’écrire sur le disque.
Un envoi qui remplace le contenu du fichier conserve ses liens. Rouvrez l’aperçu
si la version a changé. Si **Mes partages** signale un lien resté suspendu après
une interruption, révoquez-le et créez-en un nouveau pour le bon fichier.

L’API native prend en charge `GET` et `POST /api/v1/shares`, puis `PUT` et
`DELETE /api/v1/shares/{id}`. Le paramètre `path` filtre la liste. En PUT,
`null` ou l’absence d’une date retire la limite correspondante. Omettez le mot
de passe pour le conserver ou transmettez une chaîne vide pour le retirer.

WebDAV expose les liens actifs ou programmés aux clients authentifiés via
`oc:share-types` et `oc:permissions`. Les opérations OCS passent par
`/ocs/v2.php/apps/files_sharing/api/v1/shares` avec les mêmes contrôles de
propriétaire. Utilisez `shareType=3`, `permissions=1`, un mot de passe
d’application et `OCS-APIRequest: true`. L’API accepte les formulaires et le
JSON. Les listes de destinataires sont vides. La valeur `redacted` indique qu’un
lien est protégé.

Pour `expireDate`, OCS accepte une date `AAAA-MM-JJ` à minuit UTC ou un instant
RFC 3339. La date de début se règle dans l’interface web. L’URL OCS contient le
fragment LiteCloud. Le WebDAV public Nextcloud est hors du périmètre pris en
charge. Les parcours OCS restent à vérifier avec les applications clientes.
[API de partage OCS](https://docs.nextcloud.com/server/stable/developer_manual/client_apis/OCS/ocs-share-api.html).

Le schéma SQLite 8 ajoute les tables des liens et des accès temporaires. Les
accès sont associés à l’identité des fichiers. La bibliothèque `time` valide les
dates et les instants RFC 3339.
[Compatibilité des versions SQLite](administration.md#mettre-à-jour-une-instance-existante).
