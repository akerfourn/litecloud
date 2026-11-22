# Compatibilité Nextcloud

[English](../nextcloud-compatibility.md)

LiteCloud prend en charge les API Nextcloud nécessaires aux opérations courantes
sur les fichiers. L’interface web utilise l’API LiteCloud. Elle partage avec
WebDAV les opérations sur disque et les contrôles d’accès. Les tests HTTP locaux
couvrent le protocole. Il reste à valider les parcours complets avec les
applications de bureau et mobiles.

## Opérations prises en charge

| Interface     | Prise en charge                                                                            |
| ------------- | ------------------------------------------------------------------------------------------ |
| `/status.php` | Découverte, état du serveur installé et nom LiteCloud                                      |
| OCS v1/v2     | Fonctionnalités, compte connecté et révocation du jeton courant                            |
| Login Flow v2 | Connexion et autorisation dans le navigateur, jeton remis une seule fois                   |
| Basic Auth    | Mot de passe d’application révocable                                                       |
| WebDAV        | `/remote.php/dav/files/{user}/` et `/remote.php/webdav`                                    |
| Lecture       | `OPTIONS`, `PROPFIND` de profondeur 0 ou 1, `GET`, `HEAD`, Range simple                    |
| Écriture      | `PUT`, `MKCOL`, `MOVE`, `COPY` et `DELETE` vers la corbeille LiteCloud                     |
| Conditions    | `If-Match`, `If-None-Match`, `Overwrite`, `Destination` sur la même origine                |
| Métadonnées   | Identifiants stables, droits, dates, type, taille et quota                                 |
| Gros fichiers | Envois découpés v2, liste, reprise, suppression et assemblage des fragments                |
| Partage OCS   | Création, liste, modification et révocation des liens publics de fichiers en lecture seule |

Les champs Nextcloud annoncent un **profil de compatibilité 32.0**. Le serveur
conserve le nom LiteCloud et donne sa propre version via `/api/v1/server`. Les
capacités indiquent les opérations disponibles, dont le
[partage public via OCS](public-shares.md#api).

## Connexion et transferts

Renseignez l’origine HTTPS publique, sans sous-chemin. La connexion et les
destinations WebDAV utilisent cette origine. Le client reçoit son propre mot de
passe d’application après autorisation explicite dans le navigateur. C’est ce
mot de passe qu’il utilise en Basic Auth. La page d’autorisation lit un
identifiant dans le fragment de l’URL, puis le retire de la barre d’adresse.

Le client interroge le serveur avec POST. Il envoie `token` dans un formulaire
encodé pour URL ou, avec un corps vide, dans les paramètres de l’URL. Le second
format sert notamment au SDK iOS. Le serveur refuse les paramètres répétés ou
contradictoires. Le mot de passe d’application est remis une seule fois après
l’autorisation. Évitez de journaliser les paramètres, corps ou réponses de ce
parcours.
[SDK Nextcloud pour iOS](https://github.com/nextcloud/NextcloudKit/blob/HEAD/Sources/NextcloudKit/NextcloudKit%2BLogin.swift).

La version 35.0.2 du client Android demande les informations OCS du compte et
vérifie sa racine WebDAV par HEAD. Une collection accessible renvoie 200 et ses
métadonnées. La suite HTTP couvre cette séquence avec authentification et
isolation entre comptes. Le journal `nextcloud_login_poll` donne le statut de la
demande, par exemple 404 en attente ou 200 à la remise du jeton, sans
identifiant ni secret.

```sh
sudo journalctl -u litecloud --since '5 minutes ago' --no-pager \
  | grep nextcloud_login_poll
```

Un envoi accepte jusqu’à 10 000 fragments numérotés. Le serveur les liste pour
la reprise et les trie à l’assemblage. Il vérifie `OC-Total-Length` et accepte
`X-OC-Mtime` pour conserver la date du fichier. Les limites de taille et de
quota restent appliquées. Prévoyez de la place pour les fragments et le fichier
assemblé.

## Limites

- Login Flow v1, LDAP/OIDC, CalDAV, CardDAV, applications Nextcloud, Talk et
  fédération sont hors périmètre.
- Le WebDAV public Nextcloud, le partage de dossiers ou entre comptes, les
  miniatures serveur, les favoris, les versions, les API de corbeille Nextcloud
  et son chiffrement sont hors périmètre. Une suppression WebDAV envoie le
  fichier dans la corbeille de LiteCloud, accessible sur le web.
- Les propriétés DAV sont en lecture seule. `PROPPATCH` renvoie un refus dans
  une réponse multistatut. `PROPFIND` renvoie un 404 par propriété inconnue.
  `LOCK`, `UNLOCK`, `REPORT`, `Depth: infinity` et les requêtes Range à
  plusieurs portions sont hors périmètre.

Le serveur refuse les réponses qui dépasseraient 2 000 entrées ou 4 Mio de XML.
Un chemin peut comporter au plus 32 niveaux.

## Migrer les données

L’[import à l’arrêt](migration.md) copie les fichiers locaux sélectionnés, les
quotas et les empreintes de mots de passe compatibles dans un nouveau dossier
LiteCloud. Les identifiants de fichiers, sessions, mots de passe d’application,
partages, versions, corbeilles, stockages externes et seconds facteurs Nextcloud
sont hors du périmètre de l’import. Autorisez les appareils de nouveau après la
migration. Chaque serveur doit avoir l’usage exclusif de ses propres fichiers en
écriture.

## Essai d’ensemble attendu

Commencez avec un compte et un dossier de synchronisation jetables. Dans les
versions de bureau et mobiles que vous comptez utiliser, ajoutez l’URL HTTPS
puis autorisez l’appareil dans le navigateur. Vérifiez la liste, les envois
simples et découpés, les téléchargements, le déplacement, le renommage, la
copie, la suppression, la reprise après interruption, les conflits et la
révocation d’un appareil. La synchronisation propage aussi les suppressions.
Observez son comportement avant de reconnecter un dossier déjà rempli.

## Références officielles

- [Opérations WebDAV](https://docs.nextcloud.com/server/latest/developer_manual/client_apis/WebDAV/basic.html)
- [Login Flow v2](https://docs.nextcloud.com/server/latest/developer_manual/client_apis/LoginFlow/index.html#login-flow-v2)
- [Envois découpés](https://docs.nextcloud.com/server/latest/developer_manual/client_apis/WebDAV/chunking.html)
- [API OCS](https://docs.nextcloud.com/server/latest/developer_manual/client_apis/OCS/ocs-api-overview.html)
