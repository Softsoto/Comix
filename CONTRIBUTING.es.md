# Colaborar con Comix

[English](CONTRIBUTING.md) · **Español**

Gracias por querer ayudar. Puedes escribir en español o en inglés.

## Errores e ideas

Usa las plantillas de [Issues](https://github.com/Softsoto/Comix/issues/new/choose).
No subas cómics con derechos de autor: di el formato y cómo se creó el archivo.

## Cambios en el código

1. Crea una rama a partir de `main`.
2. Compila y pasa las pruebas:

       cargo build --release
       cargo test

   Las pruebas de interfaz no abren ventanas: dejan capturas en `target/ui`.
   En Linux, los paquetes necesarios están en `.github/workflows/linux.yml`.
3. Abre un PR que explique qué cambia y por qué. Si cambia la interfaz,
   incluye una captura.

Ten en cuenta:

- Los temas de época siguen el aspecto del Comix original; los cambios de
  estilo van en los otros temas o en una piel.
- Comix es GPL v2 o posterior. No se puede añadir código ni bibliotecas con
  licencias incompatibles, como UnRAR.
- Si añades una prueba con archivos, créalos tú o usa obras de dominio público.

Al enviar un cambio aceptas publicarlo con la licencia del proyecto
([COPYING](COPYING)).

© 2005-2009 Pontus Ekberg · © 2026 Sebastian Sotomontes
