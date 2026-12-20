<?xml version="1.0" encoding="UTF-8"?>
<!-- Synthetische Testdaten KIONOV im Aufbau eines WFS/ALKIS-Exports. Keine amtlichen Daten. -->
<wfs:FeatureCollection xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:kat="urn:kionov:test">
  <wfs:member>
    <kat:Flurstueck gml:id="FS.1">
      <kat:flurstueckskennzeichen>101/1</kat:flurstueckskennzeichen>
      <kat:position>
        <gml:Polygon gml:id="P1" srsName="urn:ogc:def:crs:EPSG::25832" srsDimension="2">
          <gml:exterior><gml:LinearRing><gml:posList>680000 5150000 680020 5150000 680020 5150030 680000 5150030 680000 5150000</gml:posList></gml:LinearRing></gml:exterior>
        </gml:Polygon>
      </kat:position>
    </kat:Flurstueck>
  </wfs:member>
  <wfs:member>
    <kat:Flurstueck gml:id="FS.2">
      <kat:flurstueckskennzeichen>101/2</kat:flurstueckskennzeichen>
      <kat:position>
        <gml:Surface gml:id="S2" srsName="urn:ogc:def:crs:EPSG::25832">
          <gml:patches><gml:PolygonPatch>
            <gml:exterior><gml:Ring><gml:curveMember><gml:LineString gml:id="L2"><gml:posList>680020 5150000 680045 5150000 680045 5150030</gml:posList></gml:LineString></gml:curveMember><gml:curveMember><gml:LineString gml:id="L3"><gml:posList>680045 5150030 680020 5150030 680020 5150000</gml:posList></gml:LineString></gml:curveMember></gml:Ring></gml:exterior>
            <gml:interior><gml:LinearRing><gml:pos>680030 5150010</gml:pos><gml:pos>680030 5150015</gml:pos><gml:pos>680035 5150015</gml:pos><gml:pos>680035 5150010</gml:pos><gml:pos>680030 5150010</gml:pos></gml:LinearRing></gml:interior>
          </gml:PolygonPatch></gml:patches>
        </gml:Surface>
      </kat:position>
    </kat:Flurstueck>
  </wfs:member>
  <wfs:member>
    <kat:Flurstueck gml:id="FS.3">
      <kat:flurstueckskennzeichen>101/3</kat:flurstueckskennzeichen>
      <kat:position>
        <gml:Polygon gml:id="P3" srsName="urn:ogc:def:crs:EPSG::25832">
          <gml:exterior><gml:LinearRing><gml:posList>680030 5150010 680035 5150010 680035 5150015 680030 5150015 680030 5150010</gml:posList></gml:LinearRing></gml:exterior>
        </gml:Polygon>
      </kat:position>
    </kat:Flurstueck>
  </wfs:member>
  <wfs:member>
    <kat:Flurstueck gml:id="FS.4">
      <kat:flurstueckskennzeichen>102</kat:flurstueckskennzeichen>
      <kat:position>
        <gml:Polygon gml:id="P4" srsName="urn:ogc:def:crs:EPSG::25832">
          <gml:outerBoundaryIs><gml:LinearRing><gml:coordinates>680045,5150000 680065,5150000 680065,5150030 680045,5150030 680045,5150000</gml:coordinates></gml:LinearRing></gml:outerBoundaryIs>
        </gml:Polygon>
      </kat:position>
    </kat:Flurstueck>
  </wfs:member>
</wfs:FeatureCollection>
