BeforeAll {
    if (-not $env:APPDATA) { $env:APPDATA = Join-Path $TestDrive 'appdata' }
    . "$PSScriptRoot/open-devcontainer.ps1"
}

Describe 'Remove-JsoncComments' {
    It 'leaves plain JSON unchanged' {
        Remove-JsoncComments '{"a": 1}' | Should -Be '{"a": 1}'
    }

    It 'strips a line comment' {
        Remove-JsoncComments "// comment`n{`"a`": 1}" | Should -Be "`n{`"a`": 1}"
    }

    It 'strips a block comment' {
        Remove-JsoncComments '/* comment */{"a": 1}' | Should -Be '{"a": 1}'
    }

    It 'strips an inline trailing line comment' {
        Remove-JsoncComments '{"a": 1} // trailing' | Should -Be '{"a": 1} '
    }

    It 'does not strip a URL inside a string' {
        $text = '{"url": "http://example.com"}'
        Remove-JsoncComments $text | Should -Be $text
    }

    It 'does not strip block comment markers inside a string' {
        $text = '{"key": "/* not a comment */"}'
        Remove-JsoncComments $text | Should -Be $text
    }

    It 'handles escaped quotes inside a string' {
        $text = '{"key": "value \"quoted\""}'
        Remove-JsoncComments $text | Should -Be $text
    }

    It 'produces valid JSON after stripping comments' {
        $text = "// header`n{`"name`": `"test`" /* , `"unused`": 1 */}"
        $result = Remove-JsoncComments $text | ConvertFrom-Json
        $result.name | Should -Be 'test'
    }
}

Describe 'Get-ContainerWorkspace' {
    It 'returns default path when no config exists' {
        $dir = New-Item -ItemType Directory -Path (Join-Path $TestDrive 'myproj')
        Get-ContainerWorkspace $dir.FullName | Should -Be '/workspaces/myproj'
    }

    It 'reads workspaceFolder from .devcontainer/devcontainer.json' {
        $dir = New-Item -ItemType Directory -Path (Join-Path $TestDrive 'proj1')
        $dc  = New-Item -ItemType Directory -Path (Join-Path $dir.FullName '.devcontainer')
        '{"workspaceFolder": "/app"}' | Set-Content (Join-Path $dc.FullName 'devcontainer.json')
        Get-ContainerWorkspace $dir.FullName | Should -Be '/app'
    }

    It 'reads workspaceFolder from root devcontainer.json' {
        $dir = New-Item -ItemType Directory -Path (Join-Path $TestDrive 'proj2')
        '{"workspaceFolder": "/myapp"}' | Set-Content (Join-Path $dir.FullName 'devcontainer.json')
        Get-ContainerWorkspace $dir.FullName | Should -Be '/myapp'
    }

    It 'prefers .devcontainer/ over root devcontainer.json' {
        $dir = New-Item -ItemType Directory -Path (Join-Path $TestDrive 'proj3')
        $dc  = New-Item -ItemType Directory -Path (Join-Path $dir.FullName '.devcontainer')
        '{"workspaceFolder": "/subdir"}' | Set-Content (Join-Path $dc.FullName 'devcontainer.json')
        '{"workspaceFolder": "/root"}'   | Set-Content (Join-Path $dir.FullName 'devcontainer.json')
        Get-ContainerWorkspace $dir.FullName | Should -Be '/subdir'
    }

    It 'falls back to default when workspaceFolder key is absent' {
        $dir = New-Item -ItemType Directory -Path (Join-Path $TestDrive 'proj4')
        '{"name": "mydev"}' | Set-Content (Join-Path $dir.FullName 'devcontainer.json')
        Get-ContainerWorkspace $dir.FullName | Should -Be '/workspaces/proj4'
    }

    It 'parses JSONC with comments' {
        $dir = New-Item -ItemType Directory -Path (Join-Path $TestDrive 'proj5')
        $dc  = New-Item -ItemType Directory -Path (Join-Path $dir.FullName '.devcontainer')
        "// header`n{`"workspaceFolder`": `"/app`"}" | Set-Content (Join-Path $dc.FullName 'devcontainer.json')
        Get-ContainerWorkspace $dir.FullName | Should -Be '/app'
    }

    It 'falls back to default when JSON is malformed' {
        $dir = New-Item -ItemType Directory -Path (Join-Path $TestDrive 'proj6')
        '{not valid json' | Set-Content (Join-Path $dir.FullName 'devcontainer.json')
        Get-ContainerWorkspace $dir.FullName | Should -Be '/workspaces/proj6'
    }
}

Describe 'Open-InDevcontainer' {
    It 'throws when VS Code is not found' {
        Mock Get-Command { $null }    -ParameterFilter { $Name -eq 'code' }
        Mock Test-Path   { $false }   -ParameterFilter { $Path -like '*VS Code*' }
        { Open-InDevcontainer $TestDrive } | Should -Throw '*not found*'
    }

    It 'calls Start-Process with --folder-uri and a vscode-remote URI' {
        Mock Get-Command { [PSCustomObject]@{ Source = '/usr/bin/code' } } -ParameterFilter { $Name -eq 'code' }
        Mock Start-Process {}

        Open-InDevcontainer $TestDrive

        Should -Invoke Start-Process -Times 1 -ParameterFilter {
            $FilePath -eq '/usr/bin/code' -and
            $ArgumentList[0] -eq '--folder-uri' -and
            $ArgumentList[1] -like 'vscode-remote://dev-container+*'
        }
    }
}

Describe 'Install-ContextMenu' {
    BeforeEach {
        Mock New-Item { }
        Mock Copy-Item { }
        Mock Set-ItemProperty { }
        Mock Write-Host { }
        Install-ContextMenu
    }

    It 'creates Directory\shell registry key' {
        Should -Invoke New-Item -ParameterFilter {
            $Path -like '*Directory\shell\OpenInDevcontainer*'
        }
    }

    It 'creates Directory\Background\shell registry key' {
        Should -Invoke New-Item -ParameterFilter {
            $Path -like '*Directory\Background\shell\OpenInDevcontainer*'
        }
    }

    It 'sets menu label to Open in Devcontainer' {
        Should -Invoke Set-ItemProperty -ParameterFilter {
            $Value -eq 'Open in Devcontainer'
        }
    }

    It 'copies script to install directory' {
        Should -Invoke Copy-Item -Times 1
    }

    It 'creates install directory' {
        Should -Invoke New-Item -ParameterFilter {
            $ItemType -eq 'Directory'
        }
    }
}

Describe 'Uninstall-ContextMenu' {
    BeforeEach {
        Mock Test-Path { $true }
        Mock Remove-Item { }
        Mock Write-Host { }
        Uninstall-ContextMenu
    }

    It 'removes Directory\shell registry key' {
        Should -Invoke Remove-Item -ParameterFilter {
            $Path -like '*Directory\shell\OpenInDevcontainer*' -and $Recurse
        }
    }

    It 'removes Directory\Background\shell registry key' {
        Should -Invoke Remove-Item -ParameterFilter {
            $Path -like '*Directory\Background\shell\OpenInDevcontainer*' -and $Recurse
        }
    }

    It 'removes install directory' {
        Should -Invoke Remove-Item -ParameterFilter {
            $Path -like '*appdata*' -and $Recurse
        }
    }
}
