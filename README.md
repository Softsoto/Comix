<h1><img src="assets/icons/comix/comix.svg" width="44" align="top" alt=""> Comix 5</h1>

El visor de cómics Comix, reescrito en Rust para que funcione en los equipos
de hoy. Conserva la interfaz, los iconos y los atajos de la versión 4 de 2009.

**[Descargar para Windows o Linux](https://github.com/Softsoto/Comix/releases/latest)** · en Windows es portable, no necesita instalación

![Ventana principal](images/visor.png)

## Qué hace

- Abre CBZ/ZIP, CBR/RAR, CB7/7z, CBT/tar (también gzip, bzip2 y xz), LHA,
  PDF y libros de Kindle sin DRM (AZW3/MOBI), además de imágenes sueltas:
  JPEG, PNG, GIF, TIFF, WebP y BMP. Los GIF, WebP y PNG animados se mueven.
- Archivos ZIP, 7z, RAR y PDF con contraseña.
- Recuerda en qué página dejaste cada cómic y sigue ahí al volver a abrirlo.
- Pasa al cómic o a la carpeta siguiente, y salta de diez en diez páginas.
- Doble página (con la portada sola si quieres y el espacio entre páginas a
  tu gusto), modo manga, lupa, rotación (también según el tamaño de la
  página), pantalla completa y presentación.
- Zoom con `Ctrl` + rueda desde cualquier modo, y modo de tamaño fijo.
- Ajuste de brillo, contraste, saturación y enfoque, con histograma, e
  inversión de colores para leer de noche.
- Atajos de teclado que puedes cambiar, y «Abrir con» para mandar la página a
  tus programas con las teclas 1 a 9.
- Copiar la página, guardarla como imagen o mover el archivo a la papelera.
- Biblioteca con portadas, colecciones, búsqueda, orden por nombre, tamaño o
  fecha, colección «Recientes» y carpetas vigiladas que añaden los cómics
  nuevos solas.
- Marcadores, comentarios y editor para reordenar o quitar páginas.
- 15 idiomas además del inglés, y pantallas de alta densidad.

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
| `F` · `D` · `M` | Pantalla completa · doble página · modo manga |
| `B` · `W` · `H` · `S` · `A` | Mejor ajuste · ancho · alto · tamaño fijo · zoom manual |
| `Ctrl` + rueda | Zoom |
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

Descarga `Comix-5.1.0-linux-x64.tar.gz` (x86-64, glibc 2.35 o posterior:
Ubuntu 22.04, Debian 12, Fedora 36 o más recientes). Para instalarlo en tu
usuario, con su entrada en el menú de aplicaciones:

    tar xzf Comix-5.1.0-linux-x64.tar.gz
    cd Comix-5.1.0-linux-x64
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

## Créditos y licencia

- [Comix original](https://comix.sourceforge.net/) © 2005-2009 Pontus Ekberg.
  Iconos de Victor Castillejo.
- Versión 5, en Rust © 2026 Sebastian Sotomontes.
- Iconos del proyecto Tango y tipografía DejaVu. Bibliotecas en `THIRD-PARTY.txt`.
- Los traductores figuran en Ayuda > Acerca de > Créditos.
- Las páginas de las capturas son de *Little Nemo in Slumberland*, de Winsor
  McCay (1905-1906), en dominio público.

Software libre bajo la GNU GPL, versión 2 o posterior. Ver [COPYING](COPYING).