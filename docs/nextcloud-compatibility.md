# Compatibilité Nextcloud visée

## État actuel

**Aucune compatibilité client Nextcloud n'est encore implémentée.** Les seules
routes applicatives disponibles sont `GET /healthz` et `GET /api/v1/server`.
LiteCloud ne déclare pas une fausse version de Nextcloud et n'annonce pas de
capacités inexistantes.

L'objectif est la gestion et la synchronisation des fichiers, pas la
reproduction des apps, de CalDAV, CardDAV, Talk, des documents collaboratifs ou
de la fédération.

## Ordre de travail

| Étape | Périmètre                                                 | Validation attendue                                                  |
| ----- | --------------------------------------------------------- | -------------------------------------------------------------------- |
| 1     | Comptes, isolation et stockage local                      | Deux utilisateurs ne peuvent jamais accéder aux fichiers de l'autre  |
| 2     | WebDAV sur `/remote.php/dav/files/{user}/`                | Client WebDAV générique : lister, lire, écrire, créer et déplacer    |
| 3     | Découverte, capacités OCS et authentification des clients | Connexion d'un client Nextcloud réel                                 |
| 4     | Extensions de synchronisation nécessaires                 | Synchronisation bidirectionnelle, conflits et reprise des transferts |

L'étape 2 ne suffit pas à garantir le fonctionnement des clients Nextcloud
desktop et mobiles. Les versions de clients effectivement testées devront
figurer dans une matrice de compatibilité.

## WebDAV essentiel

À implémenter puis tester :

- `OPTIONS`, `PROPFIND` avec `Depth: 0` et `Depth: 1` ; XML multistatus et
  propriétés réellement prises en charge.
- `GET` et `HEAD`, streaming et requêtes `Range`.
- `PUT` en streaming, création et remplacement atomiques.
- `MKCOL`, `DELETE`, `MOVE` et `COPY` avec autorisations et en-têtes de
  destination.
- ETag cohérents, dates de modification et préconditions `If-Match` /
  `If-None-Match` pour éviter les écrasements silencieux.
- Chemins encodés, caractères Unicode, noms longs, tailles de fichiers et
  erreurs explicites ; aucune traversée hors de la racine de l'utilisateur.

`Depth: infinity`, les propriétés personnalisées, les verrous et les autres
extensions devront être refusés proprement tant qu'ils ne sont pas supportés. Le
comportement requis sera vérifié contre les échanges des clients ciblés.

## Couche Nextcloud à prévoir

- Découverte avec `/status.php`, en documentant la stratégie de compatibilité et
  les informations annoncées.
- Capacités OCS, notamment `/ocs/v2.php/cloud/capabilities`, avec uniquement les
  fonctionnalités réellement disponibles.
- Informations utilisateur attendues par les clients.
- Authentification WebDAV via des jetons d'application et prise en charge du
  Login Flow v2 si nécessaire pour les clients retenus.
- Propriétés Nextcloud nécessaires à la synchronisation : identifiants stables,
  ETag de dossiers, quota et permissions.
- Téléversements découpés et reprise si les clients ou les gros fichiers
  l'exigent.

Les partages publics viendront après la fiabilité du stockage et de la
synchronisation. Ils ne font pas partie du premier objectif.

## Stratégie de tests

Les contrats HTTP/XML et les scénarios d'isolation seront déterministes et
locaux. Les essais manuels avec les clients compléteront ces tests : upload,
download, renommage, déplacement, suppression, conflit, interruption et reprise.

Les captures d'échanges utilisées comme fixtures devront être synthétiques ou
anonymisées, sans identifiants, jetons ni fichiers personnels. Aucune connexion
automatique à l'instance Nextcloud existante n'est nécessaire pour le socle.

## Références officielles

- [Opérations WebDAV Nextcloud](https://docs.nextcloud.com/server/latest/developer_manual/client_apis/WebDAV/basic.html)
- [Vue d'ensemble des API OCS](https://docs.nextcloud.com/server/latest/developer_manual/client_apis/OCS/ocs-api-overview.html)
- [Login Flow](https://docs.nextcloud.com/server/latest/developer_manual/client_apis/LoginFlow/index.html)
