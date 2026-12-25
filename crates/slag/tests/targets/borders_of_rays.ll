target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.RaytracingAccelerationStructure = type { i32 }
%"class.RWStructuredBuffer<float>" = type { float }
%globalParams = type { [2 x i32] }
%struct.Part_0 = type { [2 x [6 x float]], [6 x float], float }
%struct.Payload_0 = type { <4 x float>, [6 x float], [2 x [6 x float]], [2 x [6 x float]], %struct.Part_0 }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }

@globalParams = external constant %dx.types.Handle, align 4
@scene = external constant %dx.types.Handle, align 4
@results = external constant %dx.types.Handle, align 4

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32, %dx.types.Handle) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #0

; Function Attrs: nounwind
declare void @dx.op.traceRay.struct.Payload_0(i32, %dx.types.Handle, i32, i32, i32, i32, i32, float, float, float, float, float, float, float, float, %struct.Payload_0*) #2

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8, i32) #2

; Function Attrs: nounwind
declare void @dx.op.callShader.struct.Payload_0(i32, i32, %struct.Payload_0*) #2

; Function Attrs: nounwind
declare void @dx.op.callShader.struct.Part_0(i32, i32, %struct.Part_0*) #2

define void @start() {
  %1 = alloca %struct.Payload_0, align 4
  %2 = load %dx.types.Handle, %dx.types.Handle* @globalParams, align 4
  %3 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %2)  ; CreateHandleForLib(Resource)
  %4 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %3, %dx.types.ResourceProperties { i32 13, i32 8 })  ; AnnotateHandle(res,props)
  %5 = load %dx.types.Handle, %dx.types.Handle* @scene, align 4
  %6 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %5)  ; CreateHandleForLib(Resource)
  %7 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %6, %dx.types.ResourceProperties { i32 16, i32 0 })  ; AnnotateHandle(res,props)
  %8 = load %dx.types.Handle, %dx.types.Handle* @results, align 4
  %9 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %8)  ; CreateHandleForLib(Resource)
  %10 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %9, %dx.types.ResourceProperties { i32 4620, i32 4 })  ; AnnotateHandle(res,props)
  %11 = alloca %struct.Part_0, align 4
  %12 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 0, i32 0
  store float 0.000000e+00, float* %12, align 4
  %13 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 0, i32 1
  store float 0.000000e+00, float* %13, align 4
  %14 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 0, i32 2
  store float 0.000000e+00, float* %14, align 4
  %15 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 0, i32 3
  store float 0.000000e+00, float* %15, align 4
  %16 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 1, i32 0
  store float 0.000000e+00, float* %16, align 4
  %17 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 1, i32 1
  store float 0.000000e+00, float* %17, align 4
  %18 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 1, i32 2
  store float 0.000000e+00, float* %18, align 4
  %19 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 1, i32 3
  store float 0.000000e+00, float* %19, align 4
  %20 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 1, i32 4
  store float 0.000000e+00, float* %20, align 4
  %21 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 1, i32 5
  store float 0.000000e+00, float* %21, align 4
  %22 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 0, i32 0
  store float 0.000000e+00, float* %22, align 4
  %23 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 0, i32 1
  store float 0.000000e+00, float* %23, align 4
  %24 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 0, i32 2
  store float 0.000000e+00, float* %24, align 4
  %25 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 0, i32 3
  store float 0.000000e+00, float* %25, align 4
  %26 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 0, i32 4
  store float 0.000000e+00, float* %26, align 4
  %27 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 0, i32 5
  store float 0.000000e+00, float* %27, align 4
  %28 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 1, i32 0
  store float 0.000000e+00, float* %28, align 4
  %29 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 1, i32 1
  store float 0.000000e+00, float* %29, align 4
  %30 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 1, i32 2
  store float 0.000000e+00, float* %30, align 4
  %31 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 1, i32 3
  store float 0.000000e+00, float* %31, align 4
  %32 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 1, i32 4
  store float 0.000000e+00, float* %32, align 4
  %33 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 1, i32 5
  store float 0.000000e+00, float* %33, align 4
  %34 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 0, i32 0
  store float 0.000000e+00, float* %34, align 4
  %35 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 0, i32 2
  store float 0.000000e+00, float* %35, align 4
  %36 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 0, i32 4
  store float 0.000000e+00, float* %36, align 4
  %37 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 0, i32 1
  store float 0.000000e+00, float* %37, align 4
  %38 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 0, i32 3
  store float 0.000000e+00, float* %38, align 4
  %39 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 0, i32 5
  store float 0.000000e+00, float* %39, align 4
  %40 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 1, i32 0
  store float 0.000000e+00, float* %40, align 4
  %41 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 1, i32 2
  store float 0.000000e+00, float* %41, align 4
  %42 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 1, i32 4
  store float 0.000000e+00, float* %42, align 4
  %43 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 1, i32 1
  store float 0.000000e+00, float* %43, align 4
  %44 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 1, i32 3
  store float 0.000000e+00, float* %44, align 4
  %45 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 1, i32 5
  store float 0.000000e+00, float* %45, align 4
  %46 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 0, i32 0, i32 0
  store float 0.000000e+00, float* %46, align 4
  %47 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 0, i32 0, i32 1
  store float 0.000000e+00, float* %47, align 4
  %48 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 0, i32 0, i32 2
  store float 0.000000e+00, float* %48, align 4
  %49 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 0, i32 0, i32 3
  store float 0.000000e+00, float* %49, align 4
  %50 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 0, i32 0, i32 4
  store float 0.000000e+00, float* %50, align 4
  %51 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 0, i32 0, i32 5
  store float 0.000000e+00, float* %51, align 4
  %52 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 0, i32 1, i32 0
  store float 0.000000e+00, float* %52, align 4
  %53 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 0, i32 1, i32 1
  store float 0.000000e+00, float* %53, align 4
  %54 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 0, i32 1, i32 2
  store float 0.000000e+00, float* %54, align 4
  %55 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 0, i32 1, i32 3
  store float 0.000000e+00, float* %55, align 4
  %56 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 0, i32 1, i32 4
  store float 0.000000e+00, float* %56, align 4
  %57 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 0, i32 1, i32 5
  store float 0.000000e+00, float* %57, align 4
  %58 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 1, i32 0
  store float 0.000000e+00, float* %58, align 4
  %59 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 1, i32 2
  store float 0.000000e+00, float* %59, align 4
  %60 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 1, i32 4
  store float 0.000000e+00, float* %60, align 4
  %61 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 1, i32 1
  store float 0.000000e+00, float* %61, align 4
  %62 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 1, i32 3
  store float 0.000000e+00, float* %62, align 4
  %63 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 1, i32 5
  store float 0.000000e+00, float* %63, align 4
  %64 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 2
  store float 0.000000e+00, float* %64, align 4
  %65 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %4, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %66 = extractvalue %dx.types.CBufRet.i32 %65, 0
  %67 = extractvalue %dx.types.CBufRet.i32 %65, 1
  %68 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 %66, i32 0
  store float 1.000000e+00, float* %68, align 4
  %69 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 %66, i32 1
  store float 2.000000e+00, float* %69, align 4
  %70 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 %66, i32 2
  store float 3.000000e+00, float* %70, align 4
  %71 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 %66, i32 3
  store float 4.000000e+00, float* %71, align 4
  %72 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 %66, i32 4
  store float 5.000000e+00, float* %72, align 4
  %73 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 %66, i32 5
  store float 6.000000e+00, float* %73, align 4
  %74 = load float, float* %22, align 4
  %75 = load float, float* %23, align 4
  %76 = load float, float* %24, align 4
  %77 = load float, float* %25, align 4
  %78 = load float, float* %26, align 4
  %79 = load float, float* %27, align 4
  %80 = load float, float* %28, align 4
  %81 = load float, float* %29, align 4
  %82 = load float, float* %30, align 4
  %83 = load float, float* %31, align 4
  %84 = load float, float* %32, align 4
  %85 = load float, float* %33, align 4
  store float %74, float* %46, align 4
  store float %75, float* %47, align 4
  store float %76, float* %48, align 4
  store float %77, float* %49, align 4
  store float %78, float* %50, align 4
  store float %79, float* %51, align 4
  store float %80, float* %52, align 4
  store float %81, float* %53, align 4
  store float %82, float* %54, align 4
  store float %83, float* %55, align 4
  store float %84, float* %56, align 4
  store float %85, float* %57, align 4
  store float 5.000000e+00, float* %64, align 4
  %86 = mul i32 %66, 3
  %87 = add i32 %86, 1
  %88 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 1, i32 %87
  store float 3.000000e+00, float* %88, align 4
  %89 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 %67, i32 0
  store float 1.000000e+00, float* %89, align 4
  %90 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 %67, i32 1
  store float 2.000000e+00, float* %90, align 4
  %91 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 2, i32 %67, i32 2
  store float 3.000000e+00, float* %91, align 4
  %92 = add i32 4, %66
  %93 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 %67, i32 %92
  %94 = load float, float* %93, align 4
  %95 = fadd fast float %94, 1.000000e+00
  store float %95, float* %93, align 4
  %96 = add i32 %86, 2
  %97 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 0, i32 1, i32 %96
  %98 = load float, float* %97, align 4
  %99 = fmul fast float %98, 2.000000e+00
  store float %99, float* %97, align 4
  %100 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 %66, i32 0
  %101 = load float, float* %100, align 4
  %102 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 %66, i32 2
  %103 = load float, float* %102, align 4
  %104 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 %66, i32 4
  %105 = load float, float* %104, align 4
  %106 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 %66, i32 1
  %107 = load float, float* %106, align 4
  %108 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 %66, i32 3
  %109 = load float, float* %108, align 4
  %110 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 %66, i32 5
  %111 = load float, float* %110, align 4
  store float %101, float* %58, align 4
  store float %103, float* %59, align 4
  store float %105, float* %60, align 4
  store float %107, float* %61, align 4
  store float %109, float* %62, align 4
  store float %111, float* %63, align 4
  call void @dx.op.traceRay.struct.Payload_0(i32 157, %dx.types.Handle %7, i32 0, i32 255, i32 0, i32 0, i32 0, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 1.000000e+00, float 1.000000e+00, float 1.000000e+00, float 1.000000e+01, %struct.Payload_0* %1)  ; TraceRay(AccelerationStructure,RayFlags,InstanceInclusionMask,RayContributionToHitGroupIndex,MultiplierForGeometryContributionToShaderIndex,MissShaderIndex,Origin_X,Origin_Y,Origin_Z,TMin,Direction_X,Direction_Y,Direction_Z,TMax,payload)
  %112 = load float, float* %17, align 4
  %113 = load float, float* %64, align 4
  %114 = load float, float* %60, align 4
  %115 = load float, float* %63, align 4
  %116 = load float, float* %70, align 4
  %117 = load float, float* %73, align 4
  %118 = icmp eq i32 %67, 0
  %119 = select i1 %118, float %116, float %117
  %120 = fmul fast float 1.000000e+01, %119
  %121 = fadd fast float %112, %120
  %122 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 %67, i32 2
  %123 = load float, float* %122, align 4
  %124 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 3, i32 %67, i32 3
  %125 = load float, float* %124, align 4
  %126 = icmp eq i32 %66, 0
  %127 = select i1 %126, float %123, float %125
  %128 = fmul fast float 1.000000e+02, %127
  %129 = fadd fast float %121, %128
  %130 = getelementptr %struct.Payload_0, %struct.Payload_0* %1, i32 0, i32 4, i32 0, i32 %67, i32 3
  %131 = load float, float* %130, align 4
  %132 = select i1 %126, float %114, float %115
  %133 = fadd fast float %131, %132
  %134 = fmul fast float 1.000000e+03, %133
  %135 = fadd fast float %129, %134
  %136 = fadd fast float %135, %113
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %10, i32 0, i32 0, float %136, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  store float 3.000000e+00, float* %88, align 4
  store float 1.000000e+00, float* %89, align 4
  store float 2.000000e+00, float* %90, align 4
  store float 3.000000e+00, float* %91, align 4
  %137 = load float, float* %93, align 4
  %138 = fadd fast float %137, 1.000000e+00
  store float %138, float* %93, align 4
  %139 = load float, float* %97, align 4
  %140 = fmul fast float %139, 2.000000e+00
  store float %140, float* %97, align 4
  %141 = load float, float* %100, align 4
  %142 = load float, float* %102, align 4
  %143 = load float, float* %104, align 4
  %144 = load float, float* %106, align 4
  %145 = load float, float* %108, align 4
  %146 = load float, float* %110, align 4
  store float %141, float* %58, align 4
  store float %142, float* %59, align 4
  store float %143, float* %60, align 4
  store float %144, float* %61, align 4
  store float %145, float* %62, align 4
  store float %146, float* %63, align 4
  call void @dx.op.callShader.struct.Payload_0(i32 159, i32 3, %struct.Payload_0* %1)  ; CallShader(ShaderIndex,Parameter)
  %147 = load float, float* %17, align 4
  %148 = load float, float* %64, align 4
  %149 = load float, float* %60, align 4
  %150 = load float, float* %63, align 4
  %151 = load float, float* %70, align 4
  %152 = load float, float* %73, align 4
  %153 = select i1 %118, float %151, float %152
  %154 = fmul fast float 1.000000e+01, %153
  %155 = fadd fast float %147, %154
  %156 = load float, float* %122, align 4
  %157 = load float, float* %124, align 4
  %158 = select i1 %126, float %156, float %157
  %159 = fmul fast float 1.000000e+02, %158
  %160 = fadd fast float %155, %159
  %161 = load float, float* %130, align 4
  %162 = select i1 %126, float %149, float %150
  %163 = fadd fast float %161, %162
  %164 = fmul fast float 1.000000e+03, %163
  %165 = fadd fast float %160, %164
  %166 = fadd fast float %165, %148
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %10, i32 1, i32 0, float %166, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %167 = load float, float* %46, align 4
  %168 = load float, float* %47, align 4
  %169 = load float, float* %48, align 4
  %170 = load float, float* %49, align 4
  %171 = load float, float* %50, align 4
  %172 = load float, float* %51, align 4
  %173 = load float, float* %52, align 4
  %174 = load float, float* %53, align 4
  %175 = load float, float* %54, align 4
  %176 = load float, float* %55, align 4
  %177 = load float, float* %56, align 4
  %178 = load float, float* %57, align 4
  %179 = load float, float* %58, align 4
  %180 = load float, float* %59, align 4
  %181 = load float, float* %60, align 4
  %182 = load float, float* %61, align 4
  %183 = load float, float* %62, align 4
  %184 = load float, float* %63, align 4
  %185 = load float, float* %64, align 4
  %186 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 0, i32 0, i32 0
  store float %167, float* %186, align 4
  %187 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 0, i32 0, i32 1
  store float %168, float* %187, align 4
  %188 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 0, i32 0, i32 2
  store float %169, float* %188, align 4
  %189 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 0, i32 0, i32 3
  store float %170, float* %189, align 4
  %190 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 0, i32 0, i32 4
  store float %171, float* %190, align 4
  %191 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 0, i32 0, i32 5
  store float %172, float* %191, align 4
  %192 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 0, i32 1, i32 0
  store float %173, float* %192, align 4
  %193 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 0, i32 1, i32 1
  store float %174, float* %193, align 4
  %194 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 0, i32 1, i32 2
  store float %175, float* %194, align 4
  %195 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 0, i32 1, i32 3
  store float %176, float* %195, align 4
  %196 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 0, i32 1, i32 4
  store float %177, float* %196, align 4
  %197 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 0, i32 1, i32 5
  store float %178, float* %197, align 4
  %198 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 1, i32 0
  store float %179, float* %198, align 4
  %199 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 1, i32 2
  store float %180, float* %199, align 4
  %200 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 1, i32 4
  store float %181, float* %200, align 4
  %201 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 1, i32 1
  store float %182, float* %201, align 4
  %202 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 1, i32 3
  store float %183, float* %202, align 4
  %203 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 1, i32 5
  store float %184, float* %203, align 4
  %204 = getelementptr %struct.Part_0, %struct.Part_0* %11, i32 0, i32 2
  store float %185, float* %204, align 4
  call void @dx.op.callShader.struct.Part_0(i32 159, i32 4, %struct.Part_0* %11)  ; CallShader(ShaderIndex,Parameter)
  %205 = load float, float* %186, align 4
  %206 = load float, float* %187, align 4
  %207 = load float, float* %188, align 4
  %208 = load float, float* %189, align 4
  %209 = load float, float* %190, align 4
  %210 = load float, float* %191, align 4
  %211 = load float, float* %192, align 4
  %212 = load float, float* %193, align 4
  %213 = load float, float* %194, align 4
  %214 = load float, float* %195, align 4
  %215 = load float, float* %196, align 4
  %216 = load float, float* %197, align 4
  %217 = load float, float* %198, align 4
  %218 = load float, float* %199, align 4
  %219 = load float, float* %200, align 4
  %220 = load float, float* %201, align 4
  %221 = load float, float* %202, align 4
  %222 = load float, float* %203, align 4
  %223 = load float, float* %204, align 4
  store float %205, float* %46, align 4
  store float %206, float* %47, align 4
  store float %207, float* %48, align 4
  store float %208, float* %49, align 4
  store float %209, float* %50, align 4
  store float %210, float* %51, align 4
  store float %211, float* %52, align 4
  store float %212, float* %53, align 4
  store float %213, float* %54, align 4
  store float %214, float* %55, align 4
  store float %215, float* %56, align 4
  store float %216, float* %57, align 4
  store float %217, float* %58, align 4
  store float %218, float* %59, align 4
  store float %219, float* %60, align 4
  store float %220, float* %61, align 4
  store float %221, float* %62, align 4
  store float %222, float* %63, align 4
  store float %223, float* %64, align 4
  %224 = load float, float* %17, align 4
  %225 = load float, float* %64, align 4
  %226 = load float, float* %60, align 4
  %227 = load float, float* %63, align 4
  %228 = load float, float* %70, align 4
  %229 = load float, float* %73, align 4
  %230 = select i1 %118, float %228, float %229
  %231 = fmul fast float 1.000000e+01, %230
  %232 = fadd fast float %224, %231
  %233 = load float, float* %122, align 4
  %234 = load float, float* %124, align 4
  %235 = select i1 %126, float %233, float %234
  %236 = fmul fast float 1.000000e+02, %235
  %237 = fadd fast float %232, %236
  %238 = load float, float* %130, align 4
  %239 = select i1 %126, float %226, float %227
  %240 = fadd fast float %238, %239
  %241 = fmul fast float 1.000000e+03, %240
  %242 = fadd fast float %237, %241
  %243 = fadd fast float %242, %225
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %10, i32 2, i32 0, float %243, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  ret void
}

attributes #0 = { nounwind readonly }
attributes #1 = { nounwind readnone }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!13, !15}

!0 = !{!"slag"}
!1 = !{i32 1, i32 6}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 6}
!4 = !{!5, !8, !11, null}
!5 = !{!6}
!6 = !{i32 0, %struct.RaytracingAccelerationStructure* bitcast (%dx.types.Handle* @scene to %struct.RaytracingAccelerationStructure*), !"scene", i32 0, i32 0, i32 1, i32 16, i32 0, !7}
!7 = !{i32 0, i32 4}
!8 = !{!9}
!9 = !{i32 0, %"class.RWStructuredBuffer<float>"* bitcast (%dx.types.Handle* @results to %"class.RWStructuredBuffer<float>"*), !"results", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !10}
!10 = !{i32 1, i32 4}
!11 = !{!12}
!12 = !{i32 0, %globalParams* bitcast (%dx.types.Handle* @globalParams to %globalParams*), !"globalParams", i32 0, i32 0, i32 1, i32 8, null}
!13 = !{null, !"", null, !4, !14}
!14 = !{i32 0, i64 16}
!15 = !{void ()* @start, !"start", null, null, !16}
!16 = !{i32 8, i32 7}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.RaytracingAccelerationStructure = type { i32 }
%globalParams = type { [2 x i32] }
%struct.Part_0 = type { [2 x [6 x float]], [6 x float], float }
%struct.Payload_0 = type { <4 x float>, [6 x float], [2 x [6 x float]], [2 x [6 x float]], %struct.Part_0 }
%struct.Hit_0 = type { [4 x float], <2 x float> }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }

@globalParams = external constant %dx.types.Handle, align 4
@scene = external constant %dx.types.Handle, align 4

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32, %dx.types.Handle) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #0

; Function Attrs: nounwind
declare void @dx.op.traceRay.struct.Payload_0(i32, %dx.types.Handle, i32, i32, i32, i32, i32, float, float, float, float, float, float, float, float, %struct.Payload_0*) #2

define void @hits(%struct.Payload_0* %0, %struct.Hit_0* %1) {
  %3 = load %dx.types.Handle, %dx.types.Handle* @globalParams, align 4
  %4 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %3)  ; CreateHandleForLib(Resource)
  %5 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %4, %dx.types.ResourceProperties { i32 13, i32 8 })  ; AnnotateHandle(res,props)
  %6 = load %dx.types.Handle, %dx.types.Handle* @scene, align 4
  %7 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %6)  ; CreateHandleForLib(Resource)
  %8 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %7, %dx.types.ResourceProperties { i32 16, i32 0 })  ; AnnotateHandle(res,props)
  %9 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %5, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %10 = extractvalue %dx.types.CBufRet.i32 %9, 0
  %11 = extractvalue %dx.types.CBufRet.i32 %9, 1
  %12 = mul i32 %10, 3
  %13 = add i32 %12, 1
  %14 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1, i32 %13
  store float 3.000000e+00, float* %14, align 4
  %15 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 %11, i32 0
  store float 1.000000e+00, float* %15, align 4
  %16 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 %11, i32 1
  store float 2.000000e+00, float* %16, align 4
  %17 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 %11, i32 2
  store float 3.000000e+00, float* %17, align 4
  %18 = add i32 4, %10
  %19 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 %11, i32 %18
  %20 = load float, float* %19, align 4
  %21 = fadd fast float %20, 1.000000e+00
  store float %21, float* %19, align 4
  %22 = add i32 %12, 2
  %23 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 %22
  %24 = load float, float* %23, align 4
  %25 = fmul fast float %24, 2.000000e+00
  store float %25, float* %23, align 4
  %26 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 %10, i32 0
  %27 = load float, float* %26, align 4
  %28 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 %10, i32 2
  %29 = load float, float* %28, align 4
  %30 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 %10, i32 4
  %31 = load float, float* %30, align 4
  %32 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 %10, i32 1
  %33 = load float, float* %32, align 4
  %34 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 %10, i32 3
  %35 = load float, float* %34, align 4
  %36 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 %10, i32 5
  %37 = load float, float* %36, align 4
  %38 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 1, i32 0
  store float %27, float* %38, align 4
  %39 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 1, i32 2
  store float %29, float* %39, align 4
  %40 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 1, i32 4
  store float %31, float* %40, align 4
  %41 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 1, i32 1
  store float %33, float* %41, align 4
  %42 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 1, i32 3
  store float %35, float* %42, align 4
  %43 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 1, i32 5
  store float %37, float* %43, align 4
  %44 = getelementptr %struct.Hit_0, %struct.Hit_0* %1, i32 0, i32 0, i32 %11
  %45 = load float, float* %44, align 4
  %46 = getelementptr %struct.Hit_0, %struct.Hit_0* %1, i32 0, i32 1, i32 1
  %47 = load float, float* %46, align 4
  %48 = fadd fast float %45, %47
  %49 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 %10, i32 0
  store float %48, float* %49, align 4
  %50 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 %10, i32 1
  store float %48, float* %50, align 4
  %51 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 %10, i32 2
  store float %48, float* %51, align 4
  %52 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 %10, i32 3
  store float %48, float* %52, align 4
  %53 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 %10, i32 4
  store float %48, float* %53, align 4
  %54 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 %10, i32 5
  store float %48, float* %54, align 4
  %55 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 0
  %56 = load float, float* %55, align 4
  %57 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 2
  %58 = load float, float* %57, align 4
  %59 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 4
  %60 = load float, float* %59, align 4
  %61 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 1
  %62 = load float, float* %61, align 4
  %63 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 3
  %64 = load float, float* %63, align 4
  %65 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 5
  %66 = load float, float* %65, align 4
  %67 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 0
  %68 = load float, float* %67, align 4
  %69 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 2
  %70 = load float, float* %69, align 4
  %71 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 4
  %72 = load float, float* %71, align 4
  %73 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 1
  %74 = load float, float* %73, align 4
  %75 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 3
  %76 = load float, float* %75, align 4
  %77 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 5
  %78 = load float, float* %77, align 4
  %79 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 0
  store float %56, float* %79, align 4
  %80 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 1
  store float %58, float* %80, align 4
  %81 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 2
  store float %60, float* %81, align 4
  %82 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 3
  store float %62, float* %82, align 4
  %83 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 4
  store float %64, float* %83, align 4
  %84 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 5
  store float %66, float* %84, align 4
  %85 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 0
  store float %68, float* %85, align 4
  %86 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 1
  store float %70, float* %86, align 4
  %87 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 2
  store float %72, float* %87, align 4
  %88 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 3
  store float %74, float* %88, align 4
  %89 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 4
  store float %76, float* %89, align 4
  %90 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 5
  store float %78, float* %90, align 4
  call void @dx.op.traceRay.struct.Payload_0(i32 157, %dx.types.Handle %8, i32 0, i32 255, i32 0, i32 0, i32 0, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 1.000000e+00, float 1.000000e+00, float 1.000000e+00, float 1.000000e+01, %struct.Payload_0* %0)  ; TraceRay(AccelerationStructure,RayFlags,InstanceInclusionMask,RayContributionToHitGroupIndex,MultiplierForGeometryContributionToShaderIndex,MissShaderIndex,Origin_X,Origin_Y,Origin_Z,TMin,Direction_X,Direction_Y,Direction_Z,TMax,payload)
  %91 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1, i32 1
  %92 = load float, float* %91, align 4
  %93 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 2
  %94 = load float, float* %93, align 4
  %95 = load float, float* %40, align 4
  %96 = load float, float* %43, align 4
  %97 = load float, float* %51, align 4
  %98 = load float, float* %54, align 4
  %99 = icmp eq i32 %11, 0
  %100 = select i1 %99, float %97, float %98
  %101 = fmul fast float 1.000000e+01, %100
  %102 = fadd fast float %92, %101
  %103 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 %11, i32 2
  %104 = load float, float* %103, align 4
  %105 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 %11, i32 3
  %106 = load float, float* %105, align 4
  %107 = icmp eq i32 %10, 0
  %108 = select i1 %107, float %104, float %106
  %109 = fmul fast float 1.000000e+02, %108
  %110 = fadd fast float %102, %109
  %111 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 %11, i32 3
  %112 = load float, float* %111, align 4
  %113 = select i1 %107, float %95, float %96
  %114 = fadd fast float %112, %113
  %115 = fmul fast float 1.000000e+03, %114
  %116 = fadd fast float %110, %115
  %117 = fadd fast float %116, %94
  %118 = mul i32 %11, 3
  %119 = add i32 %118, %10
  %120 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1, i32 %119
  store float %117, float* %120, align 4
  ret void
}

attributes #0 = { nounwind readonly }
attributes #1 = { nounwind readnone }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!10, !11}

!0 = !{!"slag"}
!1 = !{i32 1, i32 6}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 6}
!4 = !{!5, null, !8, null}
!5 = !{!6}
!6 = !{i32 0, %struct.RaytracingAccelerationStructure* bitcast (%dx.types.Handle* @scene to %struct.RaytracingAccelerationStructure*), !"scene", i32 0, i32 0, i32 1, i32 16, i32 0, !7}
!7 = !{i32 0, i32 4}
!8 = !{!9}
!9 = !{i32 0, %globalParams* bitcast (%dx.types.Handle* @globalParams to %globalParams*), !"globalParams", i32 0, i32 0, i32 1, i32 8, null}
!10 = !{null, !"", null, !4, null}
!11 = !{void (%struct.Payload_0*, %struct.Hit_0*)* @hits, !"hits", null, null, !12}
!12 = !{i32 8, i32 10, i32 6, i32 212, i32 7, i32 24}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%globalParams = type { [2 x i32] }
%struct.Part_0 = type { [2 x [6 x float]], [6 x float], float }
%struct.Payload_0 = type { <4 x float>, [6 x float], [2 x [6 x float]], [2 x [6 x float]], %struct.Part_0 }
%struct.Hit_0 = type { [4 x float], <2 x float> }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }

@globalParams = external constant %dx.types.Handle, align 4

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32, %dx.types.Handle) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #0

; Function Attrs: noreturn nounwind
declare void @dx.op.ignoreHit(i32) #2

; Function Attrs: noreturn nounwind
declare void @dx.op.acceptHitAndEndSearch(i32) #2

define void @mayEnd(%struct.Payload_0* %0, %struct.Hit_0* %1) {
  %3 = alloca [6 x float], align 4
  %4 = alloca [12 x float], align 4
  %5 = load %dx.types.Handle, %dx.types.Handle* @globalParams, align 4
  %6 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %5)  ; CreateHandleForLib(Resource)
  %7 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %6, %dx.types.ResourceProperties { i32 13, i32 8 })  ; AnnotateHandle(res,props)
  %8 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1, i32 0
  %9 = load float, float* %8, align 4
  %10 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1, i32 1
  %11 = load float, float* %10, align 4
  %12 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1, i32 2
  %13 = load float, float* %12, align 4
  %14 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1, i32 3
  %15 = load float, float* %14, align 4
  %16 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1, i32 4
  %17 = load float, float* %16, align 4
  %18 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1, i32 5
  %19 = load float, float* %18, align 4
  %20 = getelementptr [6 x float], [6 x float]* %3, i32 0, i32 0
  store float %9, float* %20, align 4
  %21 = getelementptr [6 x float], [6 x float]* %3, i32 0, i32 1
  store float %11, float* %21, align 4
  %22 = getelementptr [6 x float], [6 x float]* %3, i32 0, i32 2
  store float %13, float* %22, align 4
  %23 = getelementptr [6 x float], [6 x float]* %3, i32 0, i32 3
  store float %15, float* %23, align 4
  %24 = getelementptr [6 x float], [6 x float]* %3, i32 0, i32 4
  store float %17, float* %24, align 4
  %25 = getelementptr [6 x float], [6 x float]* %3, i32 0, i32 5
  store float %19, float* %25, align 4
  %26 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 0
  %27 = load float, float* %26, align 4
  %28 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 2
  %29 = load float, float* %28, align 4
  %30 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 4
  %31 = load float, float* %30, align 4
  %32 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 1
  %33 = load float, float* %32, align 4
  %34 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 3
  %35 = load float, float* %34, align 4
  %36 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 5
  %37 = load float, float* %36, align 4
  %38 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 0
  %39 = load float, float* %38, align 4
  %40 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 2
  %41 = load float, float* %40, align 4
  %42 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 4
  %43 = load float, float* %42, align 4
  %44 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 1
  %45 = load float, float* %44, align 4
  %46 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 3
  %47 = load float, float* %46, align 4
  %48 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 5
  %49 = load float, float* %48, align 4
  %50 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 0
  store float %27, float* %50, align 4
  %51 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 1
  store float %29, float* %51, align 4
  %52 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 2
  store float %31, float* %52, align 4
  %53 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 3
  store float %33, float* %53, align 4
  %54 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 4
  store float %35, float* %54, align 4
  %55 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 5
  store float %37, float* %55, align 4
  %56 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 6
  store float %39, float* %56, align 4
  %57 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 7
  store float %41, float* %57, align 4
  %58 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 8
  store float %43, float* %58, align 4
  %59 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 9
  store float %45, float* %59, align 4
  %60 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 10
  store float %47, float* %60, align 4
  %61 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 11
  store float %49, float* %61, align 4
  %62 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %7, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %63 = extractvalue %dx.types.CBufRet.i32 %62, 0
  %64 = extractvalue %dx.types.CBufRet.i32 %62, 1
  %65 = mul i32 %64, 2
  %66 = add i32 %65, %63
  %67 = mul i32 %66, 3
  %68 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %67
  %69 = load float, float* %68, align 4
  %70 = add i32 %67, 1
  %71 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %70
  %72 = load float, float* %71, align 4
  %73 = add i32 %67, 2
  %74 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %73
  %75 = load float, float* %74, align 4
  %76 = mul i32 %63, 3
  %77 = getelementptr [6 x float], [6 x float]* %3, i32 0, i32 %76
  store float %75, float* %77, align 4
  %78 = add i32 %76, 1
  %79 = getelementptr [6 x float], [6 x float]* %3, i32 0, i32 %78
  store float %72, float* %79, align 4
  %80 = add i32 %76, 2
  %81 = getelementptr [6 x float], [6 x float]* %3, i32 0, i32 %80
  store float %69, float* %81, align 4
  %82 = mul i32 %64, 6
  %83 = add i32 %82, %63
  %84 = add i32 %83, 3
  %85 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %84
  store float 7.000000e+01, float* %85, align 4
  %86 = load float, float* %20, align 4
  %87 = load float, float* %21, align 4
  %88 = load float, float* %22, align 4
  %89 = load float, float* %23, align 4
  %90 = load float, float* %24, align 4
  %91 = load float, float* %25, align 4
  store float %86, float* %8, align 4
  store float %87, float* %10, align 4
  store float %88, float* %12, align 4
  store float %89, float* %14, align 4
  store float %90, float* %16, align 4
  store float %91, float* %18, align 4
  %92 = load float, float* %50, align 4
  %93 = load float, float* %51, align 4
  %94 = load float, float* %52, align 4
  %95 = load float, float* %53, align 4
  %96 = load float, float* %54, align 4
  %97 = load float, float* %55, align 4
  %98 = load float, float* %56, align 4
  %99 = load float, float* %57, align 4
  %100 = load float, float* %58, align 4
  %101 = load float, float* %59, align 4
  %102 = load float, float* %60, align 4
  %103 = load float, float* %61, align 4
  store float %92, float* %26, align 4
  store float %93, float* %28, align 4
  store float %94, float* %30, align 4
  store float %95, float* %32, align 4
  store float %96, float* %34, align 4
  store float %97, float* %36, align 4
  store float %98, float* %38, align 4
  store float %99, float* %40, align 4
  store float %100, float* %42, align 4
  store float %101, float* %44, align 4
  store float %102, float* %46, align 4
  store float %103, float* %48, align 4
  %104 = add i32 3, %64
  %105 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1, i32 %104
  store float 5.000000e+01, float* %105, align 4
  %106 = icmp eq i32 %63, 0
  br i1 %106, label %107, label %108

; <label>:107                                     ; preds = %2
  call void @dx.op.ignoreHit(i32 155)  ; IgnoreHit()
  unreachable

; <label>:108                                     ; preds = %2
  %109 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 %63, i32 %65
  store float 6.000000e+01, float* %109, align 4
  %110 = load float, float* %26, align 4
  %111 = load float, float* %28, align 4
  %112 = load float, float* %30, align 4
  %113 = load float, float* %32, align 4
  %114 = load float, float* %34, align 4
  %115 = load float, float* %36, align 4
  %116 = load float, float* %38, align 4
  %117 = load float, float* %40, align 4
  %118 = load float, float* %42, align 4
  %119 = load float, float* %44, align 4
  %120 = load float, float* %46, align 4
  %121 = load float, float* %48, align 4
  %122 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 0, i32 0
  store float %110, float* %122, align 4
  %123 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 0, i32 1
  store float %111, float* %123, align 4
  %124 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 0, i32 2
  store float %112, float* %124, align 4
  %125 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 0, i32 3
  store float %113, float* %125, align 4
  %126 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 0, i32 4
  store float %114, float* %126, align 4
  %127 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 0, i32 5
  store float %115, float* %127, align 4
  %128 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 1, i32 0
  store float %116, float* %128, align 4
  %129 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 1, i32 1
  store float %117, float* %129, align 4
  %130 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 1, i32 2
  store float %118, float* %130, align 4
  %131 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 1, i32 3
  store float %119, float* %131, align 4
  %132 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 1, i32 4
  store float %120, float* %132, align 4
  %133 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 1, i32 5
  store float %121, float* %133, align 4
  %134 = icmp eq i32 %64, 0
  br i1 %134, label %135, label %136

; <label>:135                                     ; preds = %108
  call void @dx.op.acceptHitAndEndSearch(i32 156)  ; AcceptHitAndEndSearch()
  unreachable

; <label>:136                                     ; preds = %108
  %137 = load float, float* %122, align 4
  %138 = load float, float* %123, align 4
  %139 = load float, float* %124, align 4
  %140 = load float, float* %125, align 4
  %141 = load float, float* %126, align 4
  %142 = load float, float* %127, align 4
  %143 = load float, float* %128, align 4
  %144 = load float, float* %129, align 4
  %145 = load float, float* %130, align 4
  %146 = load float, float* %131, align 4
  %147 = load float, float* %132, align 4
  %148 = load float, float* %133, align 4
  %149 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 0
  store float %137, float* %149, align 4
  %150 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 1
  store float %138, float* %150, align 4
  %151 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 2
  store float %139, float* %151, align 4
  %152 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 3
  store float %140, float* %152, align 4
  %153 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 4
  store float %141, float* %153, align 4
  %154 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 5
  store float %142, float* %154, align 4
  %155 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 0
  store float %143, float* %155, align 4
  %156 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 1
  store float %144, float* %156, align 4
  %157 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 2
  store float %145, float* %157, align 4
  %158 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 3
  store float %146, float* %158, align 4
  %159 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 4
  store float %147, float* %159, align 4
  %160 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 5
  store float %148, float* %160, align 4
  ret void
}

attributes #0 = { nounwind readonly }
attributes #1 = { nounwind readnone }
attributes #2 = { noreturn nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!7, !8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 6}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 6}
!4 = !{null, null, !5, null}
!5 = !{!6}
!6 = !{i32 0, %globalParams* bitcast (%dx.types.Handle* @globalParams to %globalParams*), !"globalParams", i32 0, i32 0, i32 1, i32 8, null}
!7 = !{null, !"", null, !4, null}
!8 = !{void (%struct.Payload_0*, %struct.Hit_0*)* @mayEnd, !"mayEnd", null, null, !9}
!9 = !{i32 8, i32 9, i32 6, i32 212, i32 7, i32 24}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWStructuredBuffer<float>" = type { float }
%globalParams = type { [2 x i32] }
%struct.Part_0 = type { [2 x [6 x float]], [6 x float], float }
%struct.Payload_0 = type { <4 x float>, [6 x float], [2 x [6 x float]], [2 x [6 x float]], %struct.Part_0 }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }

@globalParams = external constant %dx.types.Handle, align 4
@results = external constant %dx.types.Handle, align 4

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32, %dx.types.Handle) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #0

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8, i32) #2

define void @misses(%struct.Payload_0* %0) {
  %2 = alloca [6 x float], align 4
  %3 = alloca [12 x float], align 4
  %4 = alloca [12 x float], align 4
  %5 = alloca [6 x float], align 4
  %6 = load %dx.types.Handle, %dx.types.Handle* @globalParams, align 4
  %7 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %6)  ; CreateHandleForLib(Resource)
  %8 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %7, %dx.types.ResourceProperties { i32 13, i32 8 })  ; AnnotateHandle(res,props)
  %9 = load %dx.types.Handle, %dx.types.Handle* @results, align 4
  %10 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %9)  ; CreateHandleForLib(Resource)
  %11 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %10, %dx.types.ResourceProperties { i32 4620, i32 4 })  ; AnnotateHandle(res,props)
  %12 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1, i32 0
  %13 = load float, float* %12, align 4
  %14 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1, i32 1
  %15 = load float, float* %14, align 4
  %16 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1, i32 2
  %17 = load float, float* %16, align 4
  %18 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1, i32 3
  %19 = load float, float* %18, align 4
  %20 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1, i32 4
  %21 = load float, float* %20, align 4
  %22 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1, i32 5
  %23 = load float, float* %22, align 4
  %24 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 0, i32 0
  %25 = load float, float* %24, align 4
  %26 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 0, i32 1
  %27 = load float, float* %26, align 4
  %28 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 0, i32 2
  %29 = load float, float* %28, align 4
  %30 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 0, i32 3
  %31 = load float, float* %30, align 4
  %32 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 0, i32 4
  %33 = load float, float* %32, align 4
  %34 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 0, i32 5
  %35 = load float, float* %34, align 4
  %36 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 1, i32 0
  %37 = load float, float* %36, align 4
  %38 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 1, i32 1
  %39 = load float, float* %38, align 4
  %40 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 1, i32 2
  %41 = load float, float* %40, align 4
  %42 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 1, i32 3
  %43 = load float, float* %42, align 4
  %44 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 1, i32 4
  %45 = load float, float* %44, align 4
  %46 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 2, i32 1, i32 5
  %47 = load float, float* %46, align 4
  %48 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 0
  %49 = load float, float* %48, align 4
  %50 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 2
  %51 = load float, float* %50, align 4
  %52 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 4
  %53 = load float, float* %52, align 4
  %54 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 1
  %55 = load float, float* %54, align 4
  %56 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 3
  %57 = load float, float* %56, align 4
  %58 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 0, i32 5
  %59 = load float, float* %58, align 4
  %60 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 0
  %61 = load float, float* %60, align 4
  %62 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 2
  %63 = load float, float* %62, align 4
  %64 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 4
  %65 = load float, float* %64, align 4
  %66 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 1
  %67 = load float, float* %66, align 4
  %68 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 3
  %69 = load float, float* %68, align 4
  %70 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 1, i32 5
  %71 = load float, float* %70, align 4
  %72 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 0
  %73 = load float, float* %72, align 4
  %74 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 1
  %75 = load float, float* %74, align 4
  %76 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 2
  %77 = load float, float* %76, align 4
  %78 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 3
  %79 = load float, float* %78, align 4
  %80 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 4
  %81 = load float, float* %80, align 4
  %82 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 0, i32 5
  %83 = load float, float* %82, align 4
  %84 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 0
  %85 = load float, float* %84, align 4
  %86 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 1
  %87 = load float, float* %86, align 4
  %88 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 2
  %89 = load float, float* %88, align 4
  %90 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 3
  %91 = load float, float* %90, align 4
  %92 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 4
  %93 = load float, float* %92, align 4
  %94 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 0, i32 1, i32 5
  %95 = load float, float* %94, align 4
  %96 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 1, i32 0
  %97 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 1, i32 2
  %98 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 1, i32 4
  %99 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 1, i32 1
  %100 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 1, i32 3
  %101 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 1, i32 5
  %102 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 4, i32 2
  %103 = load float, float* %102, align 4
  %104 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 0
  store float %13, float* %104, align 4
  %105 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 1
  store float %15, float* %105, align 4
  %106 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 2
  store float %17, float* %106, align 4
  %107 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 3
  store float %19, float* %107, align 4
  %108 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 4
  store float %21, float* %108, align 4
  %109 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 5
  store float %23, float* %109, align 4
  %110 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 0
  store float %25, float* %110, align 4
  %111 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 1
  store float %27, float* %111, align 4
  %112 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 2
  store float %29, float* %112, align 4
  %113 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 3
  store float %31, float* %113, align 4
  %114 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 4
  store float %33, float* %114, align 4
  %115 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 5
  store float %35, float* %115, align 4
  %116 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 6
  store float %37, float* %116, align 4
  %117 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 7
  store float %39, float* %117, align 4
  %118 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 8
  store float %41, float* %118, align 4
  %119 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 9
  store float %43, float* %119, align 4
  %120 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 10
  store float %45, float* %120, align 4
  %121 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 11
  store float %47, float* %121, align 4
  %122 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 0
  store float %49, float* %122, align 4
  %123 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 1
  store float %51, float* %123, align 4
  %124 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 2
  store float %53, float* %124, align 4
  %125 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 3
  store float %55, float* %125, align 4
  %126 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 4
  store float %57, float* %126, align 4
  %127 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 5
  store float %59, float* %127, align 4
  %128 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 6
  store float %61, float* %128, align 4
  %129 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 7
  store float %63, float* %129, align 4
  %130 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 8
  store float %65, float* %130, align 4
  %131 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 9
  store float %67, float* %131, align 4
  %132 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 10
  store float %69, float* %132, align 4
  %133 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 11
  store float %71, float* %133, align 4
  %134 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 0
  store float %85, float* %134, align 4
  %135 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 1
  store float %87, float* %135, align 4
  %136 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 2
  store float %89, float* %136, align 4
  %137 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 3
  store float %91, float* %137, align 4
  %138 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 4
  store float %93, float* %138, align 4
  %139 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 5
  store float %95, float* %139, align 4
  %140 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %8, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %141 = extractvalue %dx.types.CBufRet.i32 %140, 0
  %142 = extractvalue %dx.types.CBufRet.i32 %140, 1
  %143 = mul i32 %141, 3
  %144 = add i32 %143, 1
  %145 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 %144
  store float 3.000000e+00, float* %145, align 4
  %146 = mul i32 %142, 6
  %147 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %146
  store float 1.000000e+00, float* %147, align 4
  %148 = add i32 %146, 1
  %149 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %148
  store float 2.000000e+00, float* %149, align 4
  %150 = add i32 %146, 2
  %151 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %150
  store float 3.000000e+00, float* %151, align 4
  %152 = mul i32 %142, 2
  %153 = add i32 %152, %141
  %154 = mul i32 %153, 3
  %155 = add i32 %154, 2
  %156 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %155
  %157 = load float, float* %156, align 4
  %158 = fadd fast float %157, 1.000000e+00
  store float %158, float* %156, align 4
  %159 = add i32 %143, 2
  %160 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 %159
  %161 = load float, float* %160, align 4
  %162 = fmul fast float %161, 2.000000e+00
  store float %162, float* %160, align 4
  %163 = mul i32 %141, 6
  %164 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %163
  %165 = load float, float* %164, align 4
  %166 = add i32 %163, 1
  %167 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %166
  %168 = load float, float* %167, align 4
  %169 = add i32 %163, 2
  %170 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %169
  %171 = load float, float* %170, align 4
  %172 = add i32 %163, 3
  %173 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %172
  %174 = load float, float* %173, align 4
  %175 = add i32 %163, 4
  %176 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %175
  %177 = load float, float* %176, align 4
  %178 = add i32 %163, 5
  %179 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %178
  %180 = load float, float* %179, align 4
  %181 = load float, float* %105, align 4
  %182 = load float, float* %137, align 4
  %183 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %169
  %184 = load float, float* %183, align 4
  %185 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %178
  %186 = load float, float* %185, align 4
  %187 = icmp eq i32 %142, 0
  %188 = select i1 %187, float %184, float %186
  %189 = fmul fast float 1.000000e+01, %188
  %190 = fadd fast float %181, %189
  %191 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %148
  %192 = load float, float* %191, align 4
  %193 = add i32 %146, 3
  %194 = add i32 %146, 4
  %195 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %194
  %196 = load float, float* %195, align 4
  %197 = add i32 %146, 5
  %198 = icmp eq i32 %141, 0
  %199 = select i1 %198, float %192, float %196
  %200 = fmul fast float 1.000000e+02, %199
  %201 = fadd fast float %190, %200
  %202 = select i1 %187, float %79, float %182
  %203 = select i1 %198, float %171, float %180
  %204 = fadd fast float %202, %203
  %205 = fmul fast float 1.000000e+03, %204
  %206 = fadd fast float %201, %205
  %207 = fadd fast float %206, %103
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %11, i32 0, i32 0, float %207, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %208 = load float, float* %134, align 4
  %209 = load float, float* %135, align 4
  %210 = load float, float* %136, align 4
  %211 = load float, float* %137, align 4
  %212 = load float, float* %138, align 4
  %213 = load float, float* %139, align 4
  store float %73, float* %72, align 4
  store float %75, float* %74, align 4
  store float %77, float* %76, align 4
  store float %79, float* %78, align 4
  store float %81, float* %80, align 4
  store float %83, float* %82, align 4
  store float %208, float* %84, align 4
  store float %209, float* %86, align 4
  store float %210, float* %88, align 4
  store float %211, float* %90, align 4
  store float %212, float* %92, align 4
  store float %213, float* %94, align 4
  store float %165, float* %96, align 4
  store float %168, float* %97, align 4
  store float %171, float* %98, align 4
  store float %174, float* %99, align 4
  store float %177, float* %100, align 4
  store float %180, float* %101, align 4
  store float %103, float* %102, align 4
  %214 = load float, float* %147, align 4
  %215 = load float, float* %149, align 4
  %216 = load float, float* %151, align 4
  %217 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %193
  %218 = load float, float* %217, align 4
  %219 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %194
  %220 = load float, float* %219, align 4
  %221 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %197
  %222 = load float, float* %221, align 4
  %223 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 %141, i32 0
  store float %214, float* %223, align 4
  %224 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 %141, i32 2
  store float %215, float* %224, align 4
  %225 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 %141, i32 4
  store float %216, float* %225, align 4
  %226 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 %141, i32 1
  store float %218, float* %226, align 4
  %227 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 %141, i32 3
  store float %220, float* %227, align 4
  %228 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 3, i32 %141, i32 5
  store float %222, float* %228, align 4
  ret void
}

attributes #0 = { nounwind readonly }
attributes #1 = { nounwind readnone }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!10, !12}

!0 = !{!"slag"}
!1 = !{i32 1, i32 6}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 6}
!4 = !{null, !5, !8, null}
!5 = !{!6}
!6 = !{i32 0, %"class.RWStructuredBuffer<float>"* bitcast (%dx.types.Handle* @results to %"class.RWStructuredBuffer<float>"*), !"results", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!7 = !{i32 1, i32 4}
!8 = !{!9}
!9 = !{i32 0, %globalParams* bitcast (%dx.types.Handle* @globalParams to %globalParams*), !"globalParams", i32 0, i32 0, i32 1, i32 8, null}
!10 = !{null, !"", null, !4, !11}
!11 = !{i32 0, i64 16}
!12 = !{void (%struct.Payload_0*)* @misses, !"misses", null, null, !13}
!13 = !{i32 8, i32 11, i32 6, i32 212}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%globalParams = type { [2 x i32] }
%struct.Part_0 = type { [2 x [6 x float]], [6 x float], float }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }

@globalParams = external constant %dx.types.Handle, align 4

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32, %dx.types.Handle) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #0

define void @answers(%struct.Part_0* %0) {
  %2 = load %dx.types.Handle, %dx.types.Handle* @globalParams, align 4
  %3 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %2)  ; CreateHandleForLib(Resource)
  %4 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %3, %dx.types.ResourceProperties { i32 13, i32 8 })  ; AnnotateHandle(res,props)
  %5 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %4, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %6 = extractvalue %dx.types.CBufRet.i32 %5, 0
  %7 = extractvalue %dx.types.CBufRet.i32 %5, 1
  %8 = getelementptr %struct.Part_0, %struct.Part_0* %0, i32 0, i32 1, i32 0
  %9 = load float, float* %8, align 4
  %10 = getelementptr %struct.Part_0, %struct.Part_0* %0, i32 0, i32 1, i32 2
  %11 = load float, float* %10, align 4
  %12 = getelementptr %struct.Part_0, %struct.Part_0* %0, i32 0, i32 1, i32 4
  %13 = load float, float* %12, align 4
  %14 = getelementptr %struct.Part_0, %struct.Part_0* %0, i32 0, i32 1, i32 1
  %15 = load float, float* %14, align 4
  %16 = getelementptr %struct.Part_0, %struct.Part_0* %0, i32 0, i32 1, i32 3
  %17 = load float, float* %16, align 4
  %18 = getelementptr %struct.Part_0, %struct.Part_0* %0, i32 0, i32 1, i32 5
  %19 = load float, float* %18, align 4
  %20 = getelementptr %struct.Part_0, %struct.Part_0* %0, i32 0, i32 0, i32 %6, i32 0
  store float %9, float* %20, align 4
  %21 = getelementptr %struct.Part_0, %struct.Part_0* %0, i32 0, i32 0, i32 %6, i32 1
  store float %11, float* %21, align 4
  %22 = getelementptr %struct.Part_0, %struct.Part_0* %0, i32 0, i32 0, i32 %6, i32 2
  store float %13, float* %22, align 4
  %23 = getelementptr %struct.Part_0, %struct.Part_0* %0, i32 0, i32 0, i32 %6, i32 3
  store float %15, float* %23, align 4
  %24 = getelementptr %struct.Part_0, %struct.Part_0* %0, i32 0, i32 0, i32 %6, i32 4
  store float %17, float* %24, align 4
  %25 = getelementptr %struct.Part_0, %struct.Part_0* %0, i32 0, i32 0, i32 %6, i32 5
  store float %19, float* %25, align 4
  %26 = mul i32 %6, 2
  %27 = add i32 %26, %7
  %28 = getelementptr %struct.Part_0, %struct.Part_0* %0, i32 0, i32 1, i32 %27
  store float 3.000000e+01, float* %28, align 4
  ret void
}

attributes #0 = { nounwind readonly }
attributes #1 = { nounwind readnone }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!7, !8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 6}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 6}
!4 = !{null, null, !5, null}
!5 = !{!6}
!6 = !{i32 0, %globalParams* bitcast (%dx.types.Handle* @globalParams to %globalParams*), !"globalParams", i32 0, i32 0, i32 1, i32 8, null}
!7 = !{null, !"", null, !4, null}
!8 = !{void (%struct.Part_0*)* @answers, !"answers", null, null, !9}
!9 = !{i32 8, i32 12, i32 6, i32 76}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%globalParams = type { [2 x i32] }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }
%struct.Hit_0 = type { [4 x float], <2 x float> }

@globalParams = external constant %dx.types.Handle, align 4

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32, %dx.types.Handle) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #0

; Function Attrs: nounwind
declare i1 @dx.op.reportHit.struct.Hit_0(i32, float, i32, %struct.Hit_0*) #2

define void @cuts() {
  %1 = alloca [4 x float], align 4
  %2 = load %dx.types.Handle, %dx.types.Handle* @globalParams, align 4
  %3 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %2)  ; CreateHandleForLib(Resource)
  %4 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %3, %dx.types.ResourceProperties { i32 13, i32 8 })  ; AnnotateHandle(res,props)
  %5 = alloca %struct.Hit_0, align 4
  %6 = getelementptr [4 x float], [4 x float]* %1, i32 0, i32 0
  store float 0.000000e+00, float* %6, align 4
  %7 = getelementptr [4 x float], [4 x float]* %1, i32 0, i32 1
  store float 0.000000e+00, float* %7, align 4
  %8 = getelementptr [4 x float], [4 x float]* %1, i32 0, i32 2
  store float 0.000000e+00, float* %8, align 4
  %9 = getelementptr [4 x float], [4 x float]* %1, i32 0, i32 3
  store float 0.000000e+00, float* %9, align 4
  %10 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %4, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %11 = extractvalue %dx.types.CBufRet.i32 %10, 0
  %12 = extractvalue %dx.types.CBufRet.i32 %10, 1
  %13 = mul i32 %11, 2
  %14 = add i32 %13, %12
  %15 = getelementptr [4 x float], [4 x float]* %1, i32 0, i32 %14
  store float 3.000000e+00, float* %15, align 4
  %16 = load float, float* %8, align 4
  %17 = fadd fast float %16, 4.000000e+00
  store float %17, float* %8, align 4
  %18 = load float, float* %6, align 4
  %19 = load float, float* %7, align 4
  %20 = load float, float* %8, align 4
  %21 = load float, float* %9, align 4
  %22 = getelementptr %struct.Hit_0, %struct.Hit_0* %5, i32 0, i32 0, i32 0
  store float %18, float* %22, align 4
  %23 = getelementptr %struct.Hit_0, %struct.Hit_0* %5, i32 0, i32 0, i32 2
  store float %19, float* %23, align 4
  %24 = getelementptr %struct.Hit_0, %struct.Hit_0* %5, i32 0, i32 0, i32 1
  store float %20, float* %24, align 4
  %25 = getelementptr %struct.Hit_0, %struct.Hit_0* %5, i32 0, i32 0, i32 3
  store float %21, float* %25, align 4
  %26 = getelementptr %struct.Hit_0, %struct.Hit_0* %5, i32 0, i32 1, i32 0
  store float 0.000000e+00, float* %26, align 4
  %27 = getelementptr %struct.Hit_0, %struct.Hit_0* %5, i32 0, i32 1, i32 1
  store float 2.000000e+00, float* %27, align 4
  %28 = call i1 @dx.op.reportHit.struct.Hit_0(i32 158, float 3.000000e+00, i32 1, %struct.Hit_0* %5)  ; ReportHit(THit,HitKind,Attributes)
  ret void
}

attributes #0 = { nounwind readonly }
attributes #1 = { nounwind readnone }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!7, !8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 6}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 6}
!4 = !{null, null, !5, null}
!5 = !{!6}
!6 = !{i32 0, %globalParams* bitcast (%dx.types.Handle* @globalParams to %globalParams*), !"globalParams", i32 0, i32 0, i32 1, i32 8, null}
!7 = !{null, !"", null, !4, null}
!8 = !{void ()* @cuts, !"cuts", null, null, !9}
!9 = !{i32 8, i32 8}
