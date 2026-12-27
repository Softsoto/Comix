<h1><img src="assets/icons/comix/comix.svg" width="44" align="top" alt=""> Comix 5</h1>

[English](README.md) · **Español**

El visor de cómics Comix, reescrito en Rust para que funcione en los equipos
de hoy. Conserva la interfaz, los iconos y los atajos de la versión 4 de 2009.

**[Descargar para Windows o Linux](https://github.com/Softsoto/Comix/releases/latest)** · en Windows es portable, no necesita instalación

![Cuatro de los seis temas: Clearlooks, Viñeta, Moderno y Moderno oscuro](images/temas.png)

## Qué hace

- Abre CBZ/ZIP, CBR/RAR, CB7/7z, CBT/tar (también gzip, bzip2 y xz), LHA,
  PDF y libros de Kindle sin DRM (AZW3/MOBI), además de imágenes sueltas:
  JPEG, JPEG XL, PNG, GIF, TIFF, WebP y BMP. Los GIF, WebP y PNG animados se
  mueven.
- Archivos divididos en partes (`.part1.rar`, `.r00`, `.7z.001`, `.cbz.001`):
  abras la parte que abras, se lee el cómic entero.
- Archivos ZIP, 7z, RAR y PDF con contraseña, que puede recordar si se lo
  pides (en Windows, cifrada con la protección de tu usuario).
- Modo continuo para webtoons y tiras largas: las páginas van una debajo de
  otra y se desplazan sin cortes.
- Perfiles de color de las imágenes (ICC) y escaneos CMYK de imprenta con sus
  colores reales; las imágenes enormes se ven al 100 % sin reducirse.
- Los datos de ComicInfo.xml (serie, número, autores, resumen) en Propiedades.
- Recuerda en qué página dejaste cada cómic y sigue ahí al volver a abrirlo.
- Pasa al cómic o a la carpeta siguiente, salta de diez en diez páginas, va
  a una página viendo su miniatura o abre una al azar.
- Botones atrás y adelante del ratón, doble clic para pantalla completa y
  gestos en pantallas táctiles (deslizar para pasar, pellizcar para el zoom).
- Doble página (con la portada sola si quieres y el espacio entre páginas a
  tu gusto), modo manga, lupa, rotación (también según el tamaño de la
  página), pantalla completa y presentación.
- Zoom con `Ctrl` + rueda desde cualquier modo, y modo de tamaño fijo.
- Ajuste de brillo, contraste, saturación y enfoque, con histograma, e
  inversión de colores para leer de noche.
- Atajos de teclado que puedes cambiar, y «Abrir con» para mandar la página a
  tus programas con las teclas 1 a 9.
- Copiar la página, guardarla como imagen, imprimirla o mover el archivo a la
  papelera.
- Si quieres, una sola ventana: los archivos que abras van a la que ya está
  abierta. En Windows también puede minimizarse al área de notificación.
- Biblioteca con portadas, colecciones, búsqueda, orden por nombre, tamaño o
  fecha, colección «Recientes» y carpetas vigiladas que añaden los cómics
  nuevos solas.
- Marcadores con notas, comentarios y editor para reordenar o quitar páginas.
- 15 idiomas además del inglés, y pantallas de alta densidad.
- Temas: el Clearlooks de 2009, Industrial y Niebla; Moderno y Moderno oscuro
  con tipografía Inter e iconos de línea; y Viñeta, que convierte el programa
  en una revista de cómic (cabecera de portada con el número de página,
  miniaturas como viñetas, avisos en bocadillos, trama de puntos de imprenta
  e iconos entintados).
- Pieles: cualquiera puede crear la suya en Preferencias > Apariencia, con un
  editor que muestra los cambios al momento, y compartirla como un pequeño
  archivo `.comixskin`.

## Capturas

| Doble página | Lupa |
| --- | --- |
| ![Doble página](images/doble.png) | ![Lupa](images/lupa.png) |

| Biblioteca | Editor de archivos |
| --- | --- |
| ![Biblioteca](images/biblioteca.png) | ![Editor](images/editar.png) |

| Menú Ver | Preferencias | Mejorar la imagen |
| --- | --- | --- |
| ![Menú](images/menu.png) | ![Preferencias](images/preferencias.png) | ![Mejorar](images/mejorar.png) |

## Atajos

| Tecla | Acción |
| --- | --- |
| `Av Pág` / `Re Pág` | Página siguiente / anterior |
| `Mayús+Av Pág` / `Mayús+Re Pág` | Diez páginas adelante / atrás |
| `Espacio` | Avanzar siguiendo el orden de lectura |
| `Ctrl+N` / `Ctrl+P` | Cómic siguiente / anterior de la carpeta |
| `Ctrl+Mayús+N` / `Ctrl+Mayús+P` | Carpeta siguiente / anterior |
| `Ctrl+G` · `Ctrl+Mayús+R` | Ir a una página · página al azar |
| `F` · `D` · `M` · `V` | Pantalla completa · doble página · modo manga · modo continuo |
| `B` · `W` · `H` · `S` · `A` | Mejor ajuste · ancho · alto · tamaño fijo · zoom manual |
| `Ctrl` + rueda | Zoom |
| Botones atrás / adelante del ratón | Página anterior / siguiente |
| Doble clic | Pantalla completa |
| `G` · `E` · `Tab` | Lupa · mejorar la imagen · datos de la página |
| `Ctrl+C` · `Ctrl+Mayús+S` · `Supr` | Copiar la página · guardarla · mover a la papelera |
| `1` … `9` | Órdenes de «Abrir con» |
| `Ctrl+O` · `Ctrl+L` · `Ctrl+R` | Abrir · biblioteca · recargar |

Todos se cambian en Preferencias > Atajos.

## Windows

Descarga el ZIP, descomprímelo y abre `comix.exe`. El programa no está firmado,
así que Windows SmartScreen puede mostrar un aviso la primera vez.

Los RAR se leen con el `tar.exe` incluido en Windows 10 y 11. Si no puede con
alguno, Comix prueba con WinRAR o 7-Zip cuando están instalados. Los RAR con
contraseña necesitan WinRAR o 7-Zip.

Los PDF se dibujan con un motor propio en Rust, sin programas externos.

## Linux

Descarga `Comix-5.3.0-linux-x64.tar.gz` (x86-64, glibc 2.35 o posterior:
Ubuntu 22.04, Debian 12, Fedora 36 o más recientes). Para instalarlo en tu
usuario, con su entrada en el menú de aplicaciones:

    tar xzf Comix-5.3.0-linux-x64.tar.gz
    cd Comix-5.3.0-linux-x64
    ./install.sh            # ./install.sh --uninstall para quitarlo

Funciona con X11 y Wayland. Los RAR necesitan `bsdtar` (paquete
`libarchive-tools`), `unrar` o `7z`; los RAR con contraseña, `unrar` o `7z`.

## Línea de órdenes

    comix [-f | --fullscreen] [-l | --library] [RUTA]

## Compilar

    cargo build --release
    cargo test

En Linux hacen falta además las cabeceras de X11, Wayland y OpenGL; la lista
está en `.github/workflows/linux.yml`, que compila, pasa las pruebas y abre
Comix en una pantalla virtual en cada cambio. Las pruebas de interfaz no abren
ventanas ni usan la GPU: dejan capturas en `target/ui`.

## Colaborar

Errores, ideas y cambios: ver [CONTRIBUTING.es.md](CONTRIBUTING.es.md).

## Créditos y licencia

- [Comix original](https://comix.sourceforge.net/) © 2005-2009 Pontus Ekberg.
  Iconos de Victor Castillejo.
- Versión 5, en Rust © 2026 Sebastian Sotomontes.
- Iconos del proyecto Tango y tipografía DejaVu. Tipografías Inter (Rasmus
  Andersson), Comic Neue (Craig Rozynski y Hrant Papazian) y Bangers (Vernon
  Adams), con licencia SIL OFL 1.1; sus licencias están en `assets/fonts`.
  Iconos de los temas Moderno y Viñeta dibujados para Comix. Bibliotecas en
  `THIRD-PARTY.txt`.
- Los traductores figuran en Ayuda > Acerca de > Créditos.
- Las páginas de las capturas son de *Little Nemo in Slumberland*, de Winsor
  McCay (1905-1906), en dominio público.

Software libre bajo la GNU GPL, versión 2 o posterior. Ver [COPYING](COPYING).