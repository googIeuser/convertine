"""Guard the actual VS multi-config Release flags, not just CMAKE_BUILD_TYPE."""
from pathlib import Path
import xml.etree.ElementTree as ET
root=Path(__file__).resolve().parent.parent
files=list((root/'target/release/build').glob('convertine-core-*/out/build/lib/jxl.vcxproj')) + list((root/'.deps/native').glob('*/build/lib/jxl.vcxproj'))
assert files, 'Build the release CLI first'
for file in files:
    ns={'m':'http://schemas.microsoft.com/developer/msbuild/2003'}
    project=ET.parse(file)
    for group in project.findall('m:ItemDefinitionGroup',ns):
        if "'Release|x64'" in group.attrib.get('Condition',''):
            optimization=group.find('m:ClCompile/m:Optimization',ns)
            assert optimization is not None and optimization.text=='MaxSpeed', f'{file}: Release optimization is {optimization.text if optimization is not None else None}'
            print(f'{file}: Release /O2 verified')
