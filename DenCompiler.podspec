# bboxy450-den · https://github.com/bboxy450/bboxy450-den/blob/main/ATTRIBUTION.md
Pod::Spec.new do |s|
  s.name = 'DenCompiler'
  s.version = '0.2.1'
  s.summary = 'Host-side command line compiler and verification tool for Den files.'
  s.homepage = 'https://github.com/bboxy450/bboxy450-den'
  s.author = { 'Boxy' => 'bboxy450@gmail.com' }
  s.license = { :type => 'bboxy450 Software License 1.0-Draft', :file => 'LICENSE' }
  arm = RUBY_PLATFORM.include?('arm64')
  arch = arm ? 'arm64' : 'x64'
  digest = arm ? "ac507c305ca8af84f2dcbb6dc703ac83b40718dde12d419a08e242ea1f6bef98" : "0ab74c39408c7835c2113cf4b15e95522f2efdc2c56ac508616bcc83313897d9"
  s.source = { :http => "#{s.homepage}/releases/download/v#{s.version}/bboxy450-den-macos-#{arch}.zip", :sha256 => digest }
  s.osx.deployment_target = '12.0'
  s.preserve_paths = ['bboxy450-den', 'Moon.den', 'LICENSE*', 'NOTICE', 'ATTRIBUTION.md']
end
