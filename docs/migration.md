# Préparer une migration Nextcloud

`migration inspect` inventorie en lecture seule les fichiers locaux de comptes
choisis. Il prépare la reprise ; il ne copie aucun fichier, ne crée aucun compte
LiteCloud et ne lit ni la base Nextcloud, ni `config.php`, ni ses informations
d'authentification.

## Choisir les comptes explicitement

Créer un fichier UTF-8, par exemple `mapping.json` :

```json
{
  "users": [
    {
      "quota": 10737418240,
      "source_user": "ancien-identifiant",
      "username": "alice"
    }
  ],
  "version": 1
}
```

`source_user` désigne le dossier existant dans le répertoire de données
Nextcloud ; `username` désigne le futur compte LiteCloud. Le quota est exprimé
en octets. Les doublons de source ou de destination, noms invalides, champs
inconnus, quotas nuls et versions non prises en charge sont refusés.

L'outil ne déduit pas des utilisateurs à partir de tous les dossiers racine :
`appdata_*`, les caches et les autres répertoires ne sont pas des comptes. Il
inspecte uniquement `<source_user>/files` pour chaque correspondance.

## Examiner une copie hors ligne

Utiliser une copie cohérente du répertoire de données Nextcloud, avec son
marqueur `.ncdata` ou `.ocdata`. Le verrou LiteCloud ne peut pas arrêter les
écritures de Nextcloud : une instance active peut fausser les compteurs.

```sh
litecloud-server migration inspect /copie/nextcloud/data mapping.json
litecloud-server migration inspect /copie/nextcloud/data mapping.json --json
```

En développement, remplacer le nom du binaire par
`npm run cargo -- run --locked -p litecloud-server --`. Sous Windows, utiliser
des chemins locaux adaptés. L'outil n'ouvre pas l'instance LiteCloud et ne crée
pas de dossier `data/` par défaut.

Le rapport contient le nombre de fichiers, de dossiers, les octets et les quotas
qui seraient dépassés. Le JSON versionné ajoute les détails par compte. Il ne
contient pas l'inventaire des noms de fichiers. Les contenus ne sont pas lus ;
seules les métadonnées sont parcourues, avec les limites LiteCloud de 2000
objets par dossier, 100000 par compte, 32 niveaux et 1024 octets par chemin. Un
fichier illisible au niveau des métadonnées, un lien, un objet spécial ou un nom
incompatible arrête l'inventaire au lieu de produire un résultat tronqué.

## Chiffrement et limites

La présence de `files_encryption` à la racine ou dans un compte sélectionné
arrête l'opération. Ces répertoires contiennent des clés du chiffrement serveur
Nextcloud, selon sa
[documentation officielle](https://docs.nextcloud.com/server/stable/admin_manual/configuration_files/encryption_configuration.html).
Il faut préparer un export déchiffré depuis Nextcloud avant une reprise de
fichiers ordinaires. L'outil n'exécute aucune commande de déchiffrement.

L'absence de ces marqueurs ne prouve pas l'absence de chiffrement : les clés
peuvent être déplacées et le chiffrement de bout en bout nécessite les clients.
L'inventaire ne valide ni le format ni la lisibilité du contenu des fichiers.
Les stockages externes, partages, dossiers d'équipe, corbeille, anciennes
versions, calendriers et contacts ne sont pas repris par cet outil.

Les marqueurs récents et anciens sont décrits dans le
[guide du snap Nextcloud](https://github.com/nextcloud-snap/nextcloud-snap/wiki/Wiki-Change-data-directory).
Le chemin du snap montré dans ce guide est indicatif : vérifier le dossier
effectivement configuré pour l'installation concernée.

## Suite de la reprise

La copie vers un stockage LiteCloud neuf, la création des identités et la
reconstruction de l'index restent à implémenter comme une opération de migration
cohérente. Aucun mot de passe Nextcloud n'est importé actuellement. Les seuls
fichiers ne permettent pas de retrouver les anciennes informations
d'authentification ; l'import éventuel d'empreintes devra traiter explicitement
leur format et les secrets nécessaires.

Conserver l'instance source et sa sauvegarde indépendante. Les
[sauvegardes LiteCloud](backups.md) servent ensuite aux données déjà reprises
dans le format natif.
