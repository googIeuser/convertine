"""Official Office distributions, SHA-256 checked, TEMP admin image only; no system install."""
import hashlib,json,os,pathlib,subprocess,tempfile,urllib.request,zipfile
root=pathlib.Path(__file__).resolve().parent.parent
with tempfile.TemporaryDirectory(prefix='convertine-office-') as directory:
    base=pathlib.Path(directory);engines=base/'engines';engines.mkdir()
    # LibreOffice pin follows Filee engines.json (MIT); notice: LICENSES/Filee-MIT.txt.
    # Independently verified against the official .msi.sha256 response before use.
    lo='https://download.documentfoundation.org/libreoffice/stable/26.2.6/win/x86_64/LibreOffice_26.2.6_Win_x86-64.msi'
    lo_hash=urllib.request.urlopen(lo+'.sha256',timeout=30).read().decode().split()[0]
    assert lo_hash=='f9877032fd908beb9c0ddf06df4af5c2e85f419c42e14876c4cce5aae5fb2660'
    packages=[('libreoffice',lo,lo_hash,'msi'),('pandoc','https://github.com/jgm/pandoc/releases/download/3.13/pandoc-3.13-windows-x86_64.zip','23e1f2e978a3df80db8bf65c9c59534f41a23140480cfb4f783a882ab7dc6a4e','zip')]
    for name,url,expected,kind in packages:
        archive=base/f'{name}.{kind}';digest=hashlib.sha256();size=0
        cached=root/'.deps/review/downloads'/archive.name
        url=cached.as_uri() if cached.exists() else url
        with urllib.request.urlopen(url,timeout=120) as response,archive.open('wb') as output:
            while part:=response.read(1024*1024):
                output.write(part);digest.update(part);size+=len(part)
                if size%(32*1024*1024)<1024*1024:print(name,size,flush=True)
        actual=digest.hexdigest();assert actual==expected,(name,actual,expected);print(json.dumps({'engine':name,'sha256':actual,'bytes':size}),flush=True)
        if kind=='msi':
            extracted=base/'office-image';extracted.mkdir()
            proc=subprocess.run([str(pathlib.Path(os.environ['SystemRoot'])/'System32/msiexec.exe'),'/a',str(archive),'/qn',f'TARGETDIR={extracted}','/l*v',str(base/'msi.log')],timeout=600,creationflags=subprocess.CREATE_NO_WINDOW)
            if proc.returncode:print((base/'msi.log').read_text(errors='replace')[-12000:],flush=True);raise RuntimeError(f'LibreOffice administrative extraction exit {proc.returncode}')
            program=next(extracted.rglob('soffice.exe')).parent
            os.rename(program.parent,engines/'libreoffice')
        else:
            extracted=base/'pandoc-image';extracted.mkdir()
            with zipfile.ZipFile(archive) as z:z.extractall(extracted)
            program=next(extracted.rglob('pandoc.exe')).parent
            (engines/'pandoc').mkdir();os.rename(program,engines/'pandoc/bin')
    subprocess.run(['cargo','test','-p','convertine-core','--test','office_live','--','--nocapture'],cwd=root,env={**os.environ,'CONVERTINE_ENGINES_DIR':str(engines),'CONVERTINE_TEST_OFFICE':'1','CONVERTINE_TEST_EXTERNAL_ENGINES':'1'},check=True)
print(json.dumps({'temporary_directory_removed':not base.exists()}))
