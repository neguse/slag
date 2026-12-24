target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.Texture2D<vector<float, 4> >" = type { <4 x float> }
%struct.SamplerState = type { i32 }
%day = type { [9 x i32] }
%night = type { [9 x i32] }
%struct.Item = type { [9 x i32] }
%"class.RWStructuredBuffer<Item>" = type { %struct.Item }
%"class.RWStructuredBuffer<vector<float, 4> >" = type { <4 x float> }
%globalParams = type { [2 x i32] }
%dx.types.Handle = type { i8* }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }
%dx.types.CBufRet.f32 = type { float, float, float, float }

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.sampleLevel.f32(i32, %dx.types.Handle, %dx.types.Handle, float, float, float, float, i32, i32, i32, float) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32, %dx.types.Handle, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32, %dx.types.Handle, i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.bufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8) #2

; Function Attrs: nounwind
declare void @dx.op.bufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8) #2

define void @main() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 2, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 3, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %4 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 1, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %5 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 3, i32 1, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %6 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 0, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %7 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 1, i32 2, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %8 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 3, i32 6, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %9 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 3, i32 2, i32 2, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %10 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 4, i32 7, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %11 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 3, i32 3, i32 3, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %12 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %13 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 1, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %14 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 2, i32 2, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %15 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %16 = call i32 @dx.op.threadId.i32(i32 93, i32 1)  ; ThreadId(component)
  %17 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %1, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %18 = extractvalue %dx.types.CBufRet.i32 %17, 0
  %19 = extractvalue %dx.types.CBufRet.i32 %17, 1
  %20 = icmp sgt i32 %18, 2
  %21 = select i1 %20, float 5.000000e-01, float 1.000000e+00
  %22 = uitofp i32 %15 to float
  %23 = uitofp i32 %16 to float
  %24 = fmul fast float %22, 2.500000e-01
  %25 = fmul fast float %23, 2.500000e-01
  br i1 %20, label %26, label %32

; <label>:26                                      ; preds = %0
  %27 = call %dx.types.ResRet.f32 @dx.op.sampleLevel.f32(i32 62, %dx.types.Handle %2, %dx.types.Handle %3, float %24, float %25, float undef, float undef, i32 0, i32 0, i32 undef, float 0.000000e+00)  ; SampleLevel(srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,LOD)
  %28 = extractvalue %dx.types.ResRet.f32 %27, 0
  %29 = extractvalue %dx.types.ResRet.f32 %27, 1
  %30 = extractvalue %dx.types.ResRet.f32 %27, 2
  %31 = extractvalue %dx.types.ResRet.f32 %27, 3
  br label %38

; <label>:32                                      ; preds = %0
  %33 = call %dx.types.ResRet.f32 @dx.op.sampleLevel.f32(i32 62, %dx.types.Handle %4, %dx.types.Handle %5, float %24, float %25, float undef, float undef, i32 0, i32 0, i32 undef, float 0.000000e+00)  ; SampleLevel(srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,LOD)
  %34 = extractvalue %dx.types.ResRet.f32 %33, 0
  %35 = extractvalue %dx.types.ResRet.f32 %33, 1
  %36 = extractvalue %dx.types.ResRet.f32 %33, 2
  %37 = extractvalue %dx.types.ResRet.f32 %33, 3
  br label %38

; <label>:38                                      ; preds = %32, %26
  %39 = phi float [ %28, %26 ], [ %34, %32 ]
  %40 = phi float [ %29, %26 ], [ %35, %32 ]
  %41 = phi float [ %30, %26 ], [ %36, %32 ]
  %42 = phi float [ %31, %26 ], [ %37, %32 ]
  %43 = fmul fast float %39, %21
  %44 = fmul fast float %40, %21
  %45 = fmul fast float %41, %21
  %46 = fmul fast float %42, %21
  switch i32 %15, label %49 [
    i32 0, label %47
    i32 1, label %48
  ]

; <label>:47                                      ; preds = %38
  br label %50

; <label>:48                                      ; preds = %38
  br label %50

; <label>:49                                      ; preds = %38
  br label %50

; <label>:50                                      ; preds = %49, %48, %47
  %51 = phi i1 [ true, %47 ], [ false, %48 ], [ false, %49 ]
  %52 = phi i32 [ undef, %47 ], [ %19, %48 ], [ 2, %49 ]
  br i1 %51, label %53, label %59

; <label>:53                                      ; preds = %50
  %54 = call %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32 66, %dx.types.Handle %2, i32 0, i32 %15, i32 %16, i32 undef, i32 undef, i32 undef, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %55 = extractvalue %dx.types.ResRet.f32 %54, 0
  %56 = extractvalue %dx.types.ResRet.f32 %54, 1
  %57 = extractvalue %dx.types.ResRet.f32 %54, 2
  %58 = extractvalue %dx.types.ResRet.f32 %54, 3
  br label %67

; <label>:59                                      ; preds = %50
  %60 = add i32 %52, 2
  %61 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 2, i32 %60, i1 true)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %62 = call %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32 66, %dx.types.Handle %61, i32 0, i32 %15, i32 %16, i32 undef, i32 undef, i32 undef, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %63 = extractvalue %dx.types.ResRet.f32 %62, 0
  %64 = extractvalue %dx.types.ResRet.f32 %62, 1
  %65 = extractvalue %dx.types.ResRet.f32 %62, 2
  %66 = extractvalue %dx.types.ResRet.f32 %62, 3
  br label %67

; <label>:67                                      ; preds = %59, %53
  %68 = phi float [ %55, %53 ], [ %63, %59 ]
  %69 = phi float [ %56, %53 ], [ %64, %59 ]
  %70 = phi float [ %57, %53 ], [ %65, %59 ]
  %71 = phi float [ %58, %53 ], [ %66, %59 ]
  %72 = fadd fast float %43, %68
  %73 = fadd fast float %44, %69
  %74 = fadd fast float %45, %70
  %75 = fadd fast float %46, %71
  br label %76

; <label>:76                                      ; preds = %100, %67
  %77 = phi i1 [ true, %67 ], [ %110, %100 ]
  %78 = phi float [ %72, %67 ], [ %105, %100 ]
  %79 = phi float [ %73, %67 ], [ %106, %100 ]
  %80 = phi float [ %74, %67 ], [ %107, %100 ]
  %81 = phi float [ %75, %67 ], [ %108, %100 ]
  %82 = phi i32 [ 0, %67 ], [ %109, %100 ]
  %83 = icmp slt i32 %82, %18
  br i1 %83, label %87, label %84

; <label>:84                                      ; preds = %76
  %85 = icmp eq i32 %18, 1
  %86 = and i32 %19, 1
  br i1 %85, label %111, label %117

; <label>:87                                      ; preds = %76
  br i1 %77, label %88, label %94

; <label>:88                                      ; preds = %87
  %89 = call %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32 66, %dx.types.Handle %2, i32 0, i32 %82, i32 0, i32 undef, i32 undef, i32 undef, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %90 = extractvalue %dx.types.ResRet.f32 %89, 0
  %91 = extractvalue %dx.types.ResRet.f32 %89, 1
  %92 = extractvalue %dx.types.ResRet.f32 %89, 2
  %93 = extractvalue %dx.types.ResRet.f32 %89, 3
  br label %100

; <label>:94                                      ; preds = %87
  %95 = call %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32 66, %dx.types.Handle %4, i32 0, i32 %82, i32 0, i32 undef, i32 undef, i32 undef, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %96 = extractvalue %dx.types.ResRet.f32 %95, 0
  %97 = extractvalue %dx.types.ResRet.f32 %95, 1
  %98 = extractvalue %dx.types.ResRet.f32 %95, 2
  %99 = extractvalue %dx.types.ResRet.f32 %95, 3
  br label %100

; <label>:100                                     ; preds = %94, %88
  %101 = phi float [ %90, %88 ], [ %96, %94 ]
  %102 = phi float [ %91, %88 ], [ %97, %94 ]
  %103 = phi float [ %92, %88 ], [ %98, %94 ]
  %104 = phi float [ %93, %88 ], [ %99, %94 ]
  %105 = fadd fast float %78, %101
  %106 = fadd fast float %79, %102
  %107 = fadd fast float %80, %103
  %108 = fadd fast float %81, %104
  %109 = add i32 %82, 1
  %110 = xor i1 %77, true
  br label %76

; <label>:111                                     ; preds = %84
  %112 = call %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32 59, %dx.types.Handle %6, i32 %86)  ; CBufferLoadLegacy(handle,regIndex)
  %113 = extractvalue %dx.types.CBufRet.f32 %112, 0
  %114 = extractvalue %dx.types.CBufRet.f32 %112, 1
  %115 = extractvalue %dx.types.CBufRet.f32 %112, 2
  %116 = extractvalue %dx.types.CBufRet.f32 %112, 3
  br label %123

; <label>:117                                     ; preds = %84
  %118 = call %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32 59, %dx.types.Handle %7, i32 %86)  ; CBufferLoadLegacy(handle,regIndex)
  %119 = extractvalue %dx.types.CBufRet.f32 %118, 0
  %120 = extractvalue %dx.types.CBufRet.f32 %118, 1
  %121 = extractvalue %dx.types.CBufRet.f32 %118, 2
  %122 = extractvalue %dx.types.CBufRet.f32 %118, 3
  br label %123

; <label>:123                                     ; preds = %117, %111
  %124 = phi float [ %113, %111 ], [ %119, %117 ]
  %125 = phi float [ %114, %111 ], [ %120, %117 ]
  %126 = phi float [ %115, %111 ], [ %121, %117 ]
  %127 = phi float [ %116, %111 ], [ %122, %117 ]
  %128 = fadd fast float %78, %124
  %129 = fadd fast float %79, %125
  %130 = fadd fast float %80, %126
  %131 = fadd fast float %81, %127
  %132 = icmp ugt i32 %19, 7
  br i1 %132, label %133, label %139

; <label>:133                                     ; preds = %123
  %134 = call %dx.types.ResRet.f32 @dx.op.sampleLevel.f32(i32 62, %dx.types.Handle %8, %dx.types.Handle %9, float 5.000000e-01, float 5.000000e-01, float undef, float undef, i32 0, i32 0, i32 undef, float 0.000000e+00)  ; SampleLevel(srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,LOD)
  %135 = extractvalue %dx.types.ResRet.f32 %134, 0
  %136 = extractvalue %dx.types.ResRet.f32 %134, 1
  %137 = extractvalue %dx.types.ResRet.f32 %134, 2
  %138 = extractvalue %dx.types.ResRet.f32 %134, 3
  br label %145

; <label>:139                                     ; preds = %123
  %140 = call %dx.types.ResRet.f32 @dx.op.sampleLevel.f32(i32 62, %dx.types.Handle %10, %dx.types.Handle %11, float 5.000000e-01, float 5.000000e-01, float undef, float undef, i32 0, i32 0, i32 undef, float 0.000000e+00)  ; SampleLevel(srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,LOD)
  %141 = extractvalue %dx.types.ResRet.f32 %140, 0
  %142 = extractvalue %dx.types.ResRet.f32 %140, 1
  %143 = extractvalue %dx.types.ResRet.f32 %140, 2
  %144 = extractvalue %dx.types.ResRet.f32 %140, 3
  br label %145

; <label>:145                                     ; preds = %139, %133
  %146 = phi float [ %135, %133 ], [ %141, %139 ]
  %147 = phi float [ %136, %133 ], [ %142, %139 ]
  %148 = phi float [ %137, %133 ], [ %143, %139 ]
  %149 = phi float [ %138, %133 ], [ %144, %139 ]
  %150 = fadd fast float %128, %146
  %151 = fadd fast float %129, %147
  %152 = fadd fast float %130, %148
  %153 = fadd fast float %131, %149
  %154 = icmp sgt i32 %18, 3
  %155 = and i32 %16, 1
  br i1 %154, label %156, label %163

; <label>:156                                     ; preds = %145
  %157 = mul i32 %155, 16
  %158 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %12, i32 %15, i32 %157)  ; BufferLoad(srv,index,wot)
  %159 = extractvalue %dx.types.ResRet.f32 %158, 0
  %160 = extractvalue %dx.types.ResRet.f32 %158, 1
  %161 = extractvalue %dx.types.ResRet.f32 %158, 2
  %162 = extractvalue %dx.types.ResRet.f32 %158, 3
  br label %170

; <label>:163                                     ; preds = %145
  %164 = mul i32 %155, 16
  %165 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %13, i32 %15, i32 %164)  ; BufferLoad(srv,index,wot)
  %166 = extractvalue %dx.types.ResRet.f32 %165, 0
  %167 = extractvalue %dx.types.ResRet.f32 %165, 1
  %168 = extractvalue %dx.types.ResRet.f32 %165, 2
  %169 = extractvalue %dx.types.ResRet.f32 %165, 3
  br label %170

; <label>:170                                     ; preds = %163, %156
  %171 = phi float [ %159, %156 ], [ %166, %163 ]
  %172 = phi float [ %160, %156 ], [ %167, %163 ]
  %173 = phi float [ %161, %156 ], [ %168, %163 ]
  %174 = phi float [ %162, %156 ], [ %169, %163 ]
  %175 = fadd fast float %171, %150
  %176 = fadd fast float %172, %151
  %177 = fadd fast float %173, %152
  %178 = fadd fast float %174, %153
  br i1 %154, label %179, label %181

; <label>:179                                     ; preds = %170
  %180 = mul i32 %155, 16
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %12, i32 %15, i32 %180, float %175, float %176, float %177, float %178, i8 15)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  br label %183

; <label>:181                                     ; preds = %170
  %182 = mul i32 %155, 16
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %13, i32 %15, i32 %182, float %175, float %176, float %177, float %178, i8 15)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  br label %183

; <label>:183                                     ; preds = %181, %179
  br i1 %154, label %184, label %185

; <label>:184                                     ; preds = %183
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %12, i32 %15, i32 32, i32 %18, i32 undef, i32 undef, i32 undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  br label %186

; <label>:185                                     ; preds = %183
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %13, i32 %15, i32 32, i32 %18, i32 undef, i32 undef, i32 undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  br label %186

; <label>:186                                     ; preds = %185, %184
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %14, i32 %15, i32 0, float %150, float %151, float %152, float %153, i8 15)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!27}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 0}
!4 = !{!5, !12, !18, !22}
!5 = !{!6, !8, !9, !10, !11}
!6 = !{i32 0, %"class.Texture2D<vector<float, 4> >"* undef, !"grass", i32 0, i32 0, i32 1, i32 2, i32 0, !7}
!7 = !{i32 0, i32 9}
!8 = !{i32 1, %"class.Texture2D<vector<float, 4> >"* undef, !"stone", i32 0, i32 1, i32 1, i32 2, i32 0, !7}
!9 = !{i32 2, [4 x %"class.Texture2D<vector<float, 4> >"]* undef, !"layers", i32 0, i32 2, i32 4, i32 2, i32 0, !7}
!10 = !{i32 3, %"class.Texture2D<vector<float, 4> >"* undef, !"sky.texture", i32 0, i32 6, i32 1, i32 2, i32 0, !7}
!11 = !{i32 4, %"class.Texture2D<vector<float, 4> >"* undef, !"ground.texture", i32 0, i32 7, i32 1, i32 2, i32 0, !7}
!12 = !{!13, !15, !16}
!13 = !{i32 0, %"class.RWStructuredBuffer<Item>"* undef, !"first", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !14}
!14 = !{i32 1, i32 36}
!15 = !{i32 1, %"class.RWStructuredBuffer<Item>"* undef, !"second", i32 0, i32 1, i32 1, i32 12, i1 false, i1 false, i1 false, !14}
!16 = !{i32 2, %"class.RWStructuredBuffer<vector<float, 4> >"* undef, !"colors", i32 0, i32 2, i32 1, i32 12, i1 false, i1 false, i1 false, !17}
!17 = !{i32 1, i32 16}
!18 = !{!19, !20, !21}
!19 = !{i32 0, %day* undef, !"day", i32 0, i32 1, i32 1, i32 36, null}
!20 = !{i32 1, %night* undef, !"night", i32 0, i32 2, i32 1, i32 36, null}
!21 = !{i32 2, %globalParams* undef, !"globalParams", i32 0, i32 0, i32 1, i32 8, null}
!22 = !{!23, !24, !25, !26}
!23 = !{i32 0, %struct.SamplerState* undef, !"near", i32 0, i32 0, i32 1, i32 0, null}
!24 = !{i32 1, %struct.SamplerState* undef, !"far", i32 0, i32 1, i32 1, i32 0, null}
!25 = !{i32 2, %struct.SamplerState* undef, !"sky.sampler", i32 0, i32 2, i32 1, i32 0, null}
!26 = !{i32 3, %struct.SamplerState* undef, !"ground.sampler", i32 0, i32 3, i32 1, i32 0, null}
!27 = !{void ()* @main, !"main", null, !4, !28}
!28 = !{i32 0, i64 16, i32 4, !29}
!29 = !{i32 4, i32 4, i32 1}
