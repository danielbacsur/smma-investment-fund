import platform
import subprocess


def install_ollama():
    system = platform.system()

    if system == "Darwin":
        try:
            print("Installing Ollama on macOS...")
            subprocess.run(["brew", "install", "--cask", "ollama"], check=True)
        except subprocess.CalledProcessError:
            print("Failed to install Ollama on macOS.")

    elif system == "Linux":
        try:
            print("Installing Ollama on Linux...")
            subprocess.run(
                ["curl", "-fsSL", "https://ollama.ai/install.sh", "|", "bash"],
                check=True,
                shell=True,
            )
        except subprocess.CalledProcessError:
            print("Failed to install Ollama on Linux.")

    elif system == "Windows":
        try:
            print("Installing Ollama on Windows...")

            subprocess.run(
                [
                    "powershell",
                    "-Command",
                    "Invoke-WebRequest -Uri 'https://ollama.ai/download/OllamaSetup.exe' -OutFile 'OllamaSetup.exe'",
                ],
                check=True,
            )
            subprocess.run(["OllamaSetup.exe"], check=True)
        except subprocess.CalledProcessError:
            print("Failed to install Ollama on Windows.")


if __name__ == "__main__":
    install_ollama()
