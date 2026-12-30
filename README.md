# Organizador

Ordena los archivos sueltos de una carpeta de Windows por categoría, año y mes. Está hecho en Rust.

- Enseña una vista previa y no mueve nada hasta que lo confirmas.
- Cada ordenación se puede deshacer.
- Nunca borra ni sobrescribe archivos, y no reorganiza las subcarpetas que ya tengas.
- Las copias idénticas van a «Revisar duplicados».

## Instalar

Descarga `organizador.zip` de la [última versión](https://github.com/alexp11mon/organizador/releases/latest), extráelo y ejecuta en PowerShell, dentro de la carpeta extraída:

```powershell
powershell -ExecutionPolicy Bypass -File .\instalar.ps1
```

Se instala para tu usuario, sin permisos de administrador, en `%LOCALAPPDATA%\Programs\Organizador`. Añade un acceso en el menú Inicio y el atajo Ctrl+Alt+O. El programa no está firmado, así que Windows puede pedir confirmación la primera vez.

También se puede elegir en [windows-11-auto-setup](https://github.com/alexp11mon/windows-11-auto-setup).

## Reglas propias

En «Categorías», pulsa «Editar mis reglas». Cada regla es una carpeta y las palabras que la eligen:

```json
{ "Facturas y recibos": ["factura", "invoice"] }
```

## Desarrollo

```powershell
cargo test
cargo build --release
.\instalar.ps1
```

`.\empaquetar.ps1` (PowerShell 7) crea los dos archivos que hay que subir en cada versión.