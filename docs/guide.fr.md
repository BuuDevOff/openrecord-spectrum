# OR Spectrum : guide

[In English](guide.md)

## L'ajouter à une scène

1. Installez le plugin et activez-le dans le Marketplace d'OpenRecord. Il
   demande deux autorisations : donner une image, et savoir de quoi un son est
   fait. Il reçoit des niveaux, des bandes et des points de l'onde, qu'il dessine
   et ne garde pas.
2. Dans Production, choisissez **Ajouter une source > Plugin**, puis OR Spectrum.
3. Le menu de la source contient les réglages. Ajoutez la source plusieurs fois
   pour montrer plusieurs sons ou plusieurs styles : chacune a ses réglages.

Le fond est transparent : placez-la sur ce que vous voulez.

## Les réglages

| Réglage | Ce qu'il fait |
|---|---|
| Son | Tout le mixage, ou une source, un bus ou une piste |
| Style | Barres, barres horizontales, les deux en miroir, ligne, ligne remplie, forme d'onde, cercle de barres, cercle en ligne, indicateur de niveau |
| Apparence | Un préréglage, ou **Le mien** pour choisir ce qui suit |
| Première, deuxième et troisième couleur | Le dégradé. Donnez trois fois la même couleur pour une couleur unie. Une couleur peut être transparente |
| Bandes | Le nombre de barres, pour chaque côté. Il y en a moins quand l'image n'a pas la place. Pour l'indicateur, le nombre de segments |
| Épaisseur | La part de sa place qu'une barre occupe ; l'écart est le reste. Pour une ligne, son épaisseur. À 100 %, l'indicateur n'a pas de segments |
| Arrondi | Celui du bout des barres |
| Halo | La lumière autour des formes. À 0 il n'y en a pas, et l'image coûte moins à dessiner |
| Gauche et droite | **Mélangés** : les deux en un. **Séparés** : la gauche à gauche, la droite à droite ; les deux rangées de l'indicateur ; vers le haut et vers le bas pour les barres en miroir. **En miroir** : les graves des deux côtés se rejoignent au milieu |
| Lissage | Le temps que les niveaux mettent à monter et à descendre |
| Plancher | Les sons plus faibles ne montrent rien |
| Gain | Monte ou baisse ce qui est montré, pas ce qui est entendu |
| Pulsation avec les basses | Les formes grandissent et le halo s'éclaire quand une percussion ou une basse frappe. 0 l'arrête |
| Image | La taille, et le nombre d'images par seconde |

Les couleurs, les bandes, l'épaisseur, l'arrondi et le halo ne sont proposés que
quand **Apparence** est sur **Le mien** : un préréglage les fixe.

Avec **Le mien**, les couleurs vont des graves aux aigus, et du plus faible au
plus fort pour l'indicateur de niveau. Certains préréglages vont du plus faible
au plus fort partout.

## Bon à savoir

- Les barres restent basses : montez le **Gain**, ou rapprochez le **Plancher**
  de 0. Elles sont toujours en haut : faites l'inverse.
- La forme d'onde mélange les deux côtés : **Gauche et droite** n'y change rien.
- Rien n'est dessiné tant que le son est silencieux et les formes au repos.
- Une source qui n'est pas affichée cesse d'écouter après quelques secondes.
- 1920 x 1080 à 60 par seconde déplace bien plus de données que 1280 x 360.
  Prenez la plus petite taille qui rend bien, ou 30 par seconde.
