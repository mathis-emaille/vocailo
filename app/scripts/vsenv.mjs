// Lance une commande dans l'environnement MSVC (vcvars64) avec le SDK Vulkan, requis pour
// compiler les shaders Vulkan de whisper.cpp. Usage : node scripts/vsenv.mjs <commande...>
import { execSync } from "node:child_process";
import { existsSync, readdirSync } from "node:fs";

export function vsenvCommand(cmd) {
  const vswhere = `${process.env["ProgramFiles(x86)"]}\\Microsoft Visual Studio\\Installer\\vswhere.exe`;
  const vs = execSync(`"${vswhere}" -latest -products * -property installationPath`).toString().trim();
  const vcvars = `${vs}\\VC\\Auxiliary\\Build\\vcvars64.bat`;
  let sdk = process.env.VULKAN_SDK;
  if (!sdk && existsSync("C:\\VulkanSDK")) {
    const v = readdirSync("C:\\VulkanSDK").sort().pop();
    if (v) sdk = `C:\\VulkanSDK\\${v}`;
  }
  if (!sdk) throw new Error("SDK Vulkan introuvable : winget install KhronosGroup.VulkanSDK");
  // CMake livré avec Visual Studio : celui du PATH peut ne pas connaître le générateur de cette version.
  const cmake = process.env.CMAKE ?? `${vs}\\Common7\\IDE\\CommonExtensions\\Microsoft\\CMake\\CMake\\bin\\cmake.exe`;
  const clang = process.env.LIBCLANG_PATH ?? `${process.env.LOCALAPPDATA}\\vocailo-build\\libclang\\clang\\native`;
  return `call "${vcvars}" >nul && set "LIBCLANG_PATH=${clang}" && set "CMAKE=${cmake}" && set "VULKAN_SDK=${sdk}" && set "PATH=${sdk}\\Bin;%PATH%" && ${cmd}`;
}

if (process.argv[1]?.endsWith("vsenv.mjs")) {
  execSync(vsenvCommand(process.argv.slice(2).join(" ")), { stdio: "inherit", shell: "cmd.exe" });
}
