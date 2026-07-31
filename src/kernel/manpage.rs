//! Man page system for ANKH OS shell.

use crate::kernel::io::early_print;

pub fn show_man(command: &str) {
    match command {
        "ls" => {
            early_print("LS(1) - User Commands\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    ls - list directory contents\n");
            early_print("\n");
            early_print("SYNOPSIS\n");
            early_print("    ls [path]\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    List files and directories in the specified path.\n");
            early_print("    If no path is given, lists the current directory.\n");
        }
        "cat" => {
            early_print("CAT(1) - User Commands\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    cat - concatenate and display files\n");
            early_print("\n");
            early_print("SYNOPSIS\n");
            early_print("    cat <file>\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Display the contents of a file.\n");
        }
        "cp" => {
            early_print("CP(1) - User Commands\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    cp - copy files and directories\n");
            early_print("\n");
            early_print("SYNOPSIS\n");
            early_print("    cp <source> <destination>\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Copy source to destination. If source is a directory,\n");
            early_print("    copies recursively.\n");
        }
        "mv" => {
            early_print("MV(1) - User Commands\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    mv - move (rename) files\n");
            early_print("\n");
            early_print("SYNOPSIS\n");
            early_print("    mv <source> <destination>\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Rename source to destination, or move source into dest dir.\n");
        }
        "rm" => {
            early_print("RM(1) - User Commands\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    rm - remove files or directories\n");
            early_print("\n");
            early_print("SYNOPSIS\n");
            early_print("    rm <file>\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Remove the specified file. Use -r for directories.\n");
        }
        "mkdir" => {
            early_print("MKDIR(1) - User Commands\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    mkdir - make directories\n");
            early_print("\n");
            early_print("SYNOPSIS\n");
            early_print("    mkdir <directory>\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Create a new directory at the specified path.\n");
        }
        "echo" => {
            early_print("ECHO(1) - User Commands\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    echo - display a line of text\n");
            early_print("\n");
            early_print("SYNOPSIS\n");
            early_print("    echo <text>\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Output the given text to standard output.\n");
        }
        "grep" => {
            early_print("GREP(1) - Text Processing\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    grep - search text using patterns\n");
            early_print("\n");
            early_print("SYNOPSIS\n");
            early_print("    grep <pattern> <file>\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Search for lines matching the pattern in the given file.\n");
        }
        "clear" => {
            early_print("CLEAR(1) - User Commands\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    clear - clear the terminal screen\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Clears all visible text from the terminal.\n");
        }
        "uptime" => {
            early_print("UPTIME(1) - System Info\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    uptime - show how long the system has been running\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Display system uptime in seconds since boot.\n");
        }
        "version" | "ver" => {
            early_print("VERSION(1) - System Info\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    version - show kernel version information\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Display ANKH OS version, compiler, and feature info.\n");
        }
        "help" | "h" => {
            early_print("HELP(1) - User Commands\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    help - display available commands\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Show a list of all available shell commands.\n");
        }
        "man" => {
            early_print("MAN(1) - User Commands\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    man - display manual page for a command\n");
            early_print("\n");
            early_print("SYNOPSIS\n");
            early_print("    man <command>\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Show the manual page for the specified command.\n");
        }
        "theme" => {
            early_print("THEME(1) - User Commands\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    theme - switch display color theme\n");
            early_print("\n");
            early_print("SYNOPSIS\n");
            early_print("    theme [number]\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Switch the TUI color theme. Run 'theme' without arguments\n");
            early_print("    to list available themes.\n");
        }
        "sysinfo" => {
            early_print("SYSINFO(1) - System Info\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    sysinfo - display detailed system information\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Show kernel version, CPU, memory, disk, and security info.\n");
        }
        "install" => {
            early_print("INSTALL(1) - System\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    install - run the OS installer wizard\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Launch the ANKH OS installation wizard.\n");
            early_print("    NOTE: This is a demonstration stub.\n");
        }
        "ps" => {
            early_print("PS(1) - Disk & System\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    ps - list running processes\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Display PID, state, and name for all running processes.\n");
        }
        "mem" => {
            early_print("MEM(1) - Disk & System\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    mem - show memory usage\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Display heap memory information.\n");
        }
        "df" => {
            early_print("DF(1) - Disk & System\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    df - report file system disk space usage\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Show size, used, and available space for mounted filesystems.\n");
        }
        "net" => {
            early_print("NET(1) - Network\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    net - show network interface information\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Display network interface status and configuration.\n");
        }
        "reboot" => {
            early_print("REBOOT(1) - System\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    reboot - restart the system\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Perform a system reboot via ACPI.\n");
        }
        "halt" => {
            early_print("HALT(1) - System\n");
            early_print("\n");
            early_print("NAME\n");
            early_print("    halt - stop the system\n");
            early_print("\n");
            early_print("DESCRIPTION\n");
            early_print("    Shut down the CPU via ACPI halt.\n");
        }
        _ => {
            early_print("No manual entry for ");
            early_print(command);
            early_print("\n");
            early_print("Try 'man man' for a list of available pages.\n");
        }
    }
}
